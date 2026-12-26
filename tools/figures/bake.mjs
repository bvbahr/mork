// Bakes mork's own glTF figures from art/ and the pinned UAL sources, reads each baked GLB back
// through the core's exact composition rules, stops on any missed check, and writes canonical
// uncompressed pack files whose digests match assets/figures.json.
//
// Usage:
//   node tools/figures/bake.mjs --ual1 <path> --ual2 <path> --out <dir>
//       [--pin <assets/figures.json>] [--write-pin] [--margins]

import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { buildZombie1 } from '../../art/figures/zombie_1.ts';
import { canonicalJson, readGlb } from '../../art/lib/glb.ts';
import {
  add,
  applyXform,
  clamp,
  composeXform,
  cross,
  DEG,
  dot,
  fk,
  groundOffset,
  ID,
  IDENTITY,
  len,
  matToQuat,
  mulMM,
  mulMV,
  qinv,
  qmul,
  qnorm,
  qrot,
  quatAngleDeg,
  quatToMat,
  RAD,
  scale,
  slerp,
  sub,
  unit,
} from '../../art/lib/math.ts';
import { obbPenetration } from '../../art/lib/shapes.ts';

/** @typedef {import('../../art/lib/math.ts').Vec3} Vec3 */
/** @typedef {import('../../art/lib/math.ts').Quat} Quat */
/** @typedef {import('../../art/lib/math.ts').Mat3} Mat3 */
/** @typedef {import('../../art/lib/math.ts').Xform} Xform */
/** @typedef {import('../../art/lib/math.ts').Extent} Extent */
/** @typedef {import('../../art/figures/zombie_1.ts').FigureCheckSpec} FigureCheckSpec */
/** @typedef {import('../../art/lib/glb.ts').FigureExtrasMork} FigureExtrasMork */

const TOL = 1e-5;
const KEY_DT_F32_MARGIN = 1.1920928955078125e-7; // f32::EPSILON
const KEY_DT_MIN = 1e-3 * (1 - KEY_DT_F32_MARGIN);
const KEY_DT_MAX = 10 * (1 + KEY_DT_F32_MARGIN);
const SUB = 8;
const LIMIT = {
  restMm: 1.0,
  plantedWanderMm: 50.0,
  plantedGapMm: 30.0,
  bandM: 0.030,
  leavingWanderMm: 50.0,
  landingWanderMm: 75.0,
  midSwingMm: 30.0,
  underMm: 0.0,
  ankleCorrStepMm: 28.0,
  kneeSpeedMm: 80.0,
  endIdentityDeg: 1e-3, // f32 quaternion round-trip through W(p) * q_local * W(b)^-1 is <= ~1e-5 deg
  hitLateKeys: 1.0,
  restartJumpMm: 5.0,
  quatStepDeg: 90.0,
  handObbMm: 10.0,
  lowerBodyMaxYawDeg: 90.0,
  lowerBodyMaxJointTwistDeg: 45.0,
};

/**
 * @typedef {{
 *   name: string,
 *   measured: string,
 *   limit: string,
 *   margin: string,
 *   ok: boolean,
 *   detail?: string,
 * }} MarginRow
 */

/**
 * @typedef {{
 *   ok: boolean,
 *   rows: MarginRow[],
 *   failures: string[],
 *   worstDistanceMarginMm: number,
 * }} CheckReport
 */

/**
 * @typedef {{
 *   root: Vec3,
 *   quat: Quat[],
 *   mat: Mat3[],
 * }} LoopFrame
 */

/**
 * @typedef {{
 *   keys: number,
 *   dt: number,
 *   span: number,
 *   frames: LoopFrame[],
 *   duplicateSeam: boolean,
 *   seamAngleDeg: number,
 *   seamRootMm: number,
 * }} LoopClip
 */

/**
 * @typedef {{
 *   present: boolean[],
 *   rotations: Quat[],
 *   walkBlendWeight: number,
 *   dropMetres: number,
 * }} OverlayFrame
 */

/**
 * @typedef {{
 *   keys: number,
 *   dt: number,
 *   duration: number,
 *   walkBlend: boolean[],
 *   frames: OverlayFrame[],
 * }} OverlayClip
 */

/**
 * @typedef {{
 *   yawLimitRad: number,
 *   spine: { bone: number, share: number }[],
 * }} DecodedLowerBody
 */

/**
 * @typedef {{
 *   bones: string[],
 *   boneIndex: Map<string, number>,
 *   parents: number[],
 *   heads: Vec3[],
 *   extents: Extent[],
 *   vertsByBone: Vec3[][],
 *   uniqueVertsByBone: Vec3[][],
 *   extras: FigureExtrasMork,
 *   lowerBody: DecodedLowerBody | null,
 *   idle: LoopClip,
 *   walk: LoopClip,
 *   attack: OverlayClip,
 *   flinch: OverlayClip,
 *   compose: (opts?: { speed?: number, cursor?: number, idleTime?: number, attack?: number | null, flinch?: number | null, lowerBodyTurn?: number }) => { root: Vec3, rot: Mat3[], x: Xform[] },
 * }} DecodedFigure
 */

/** @param {number} x */
function mm(x) {
  return x * 1000;
}

/** @param {Vec3[]} pts */
function spreadXZ(pts) {
  let maxDist = 0;
  for (let i = 0; i < pts.length; i++) {
    const a = pts[i];
    if (!a) continue;
    for (let j = i + 1; j < pts.length; j++) {
      const b = pts[j];
      if (!b) continue;
      const dx = a[0] - b[0];
      const dz = a[2] - b[2];
      const d = Math.sqrt(dx * dx + dz * dz);
      if (d > maxDist) maxDist = d;
    }
  }
  return maxDist;
}

/** @param {Vec3[]} pts */
function dedupVec3(pts) {
  /** @type {Vec3[]} */
  const out = [];
  for (const p of pts) {
    let seen = false;
    for (const q of out) {
      if (Math.abs(p[0] - q[0]) < 1e-6 && Math.abs(p[1] - q[1]) < 1e-6 && Math.abs(p[2] - q[2]) < 1e-6) {
        seen = true;
        break;
      }
    }
    if (!seen) out.push(p);
  }
  return out;
}

/**
 * @param {number[]} vec
 * @returns {Vec3}
 */
function asVec3(vec) {
  return [vec[0] ?? 0, vec[1] ?? 0, vec[2] ?? 0];
}

/**
 * @param {number[]} vec
 * @returns {Quat}
 */
function asQuat(vec) {
  return qnorm([vec[0] ?? 0, vec[1] ?? 0, vec[2] ?? 0, vec[3] ?? 1]);
}

/** @typedef {{ x: number, y: number }} CurvePoint */
/** @typedef {{ points: CurvePoint[], below: (level: number, periodic?: boolean) => [number, number][], minimaIn: (lo: number, hi: number) => CurvePoint[], maxIn: (lo: number, hi: number) => CurvePoint }} CurveAnalysis */

/** @param {(x: number) => number} f @param {number} lo @param {number} hi @param {boolean} wantMax @returns {CurvePoint} */
function refineExtremum(f, lo, hi, wantMax) {
  const phi = (Math.sqrt(5) - 1) / 2;
  let [a, b, yA, yB] = [lo, hi, f(lo), f(hi)];
  let [x1, x2] = [b - phi * (b - a), a + phi * (b - a)];
  let [y1, y2] = [f(x1), f(x2)];
  for (let it = 0; it < 40; it++) {
    if (wantMax ? y1 > y2 || (y1 === y2 && yA > yB) : y1 < y2 || (y1 === y2 && yA < yB)) {
      [b, yB, x2, y2] = [x2, y2, x1, y1];
      x1 = b - phi * (b - a);
      y1 = f(x1);
    } else {
      [a, yA, x1, y1] = [x1, y1, x2, y2];
      x2 = a + phi * (b - a);
      y2 = f(x2);
    }
  }
  const x = 0.5 * (a + b);
  return { x, y: f(x) };
}

/** @param {(x: number) => number} f @param {number} a @param {number} b @param {number} fa @param {number} level */
function bisectLevel(f, a, b, fa, level) {
  let [lo, hi] = [a, b];
  for (let it = 0; it < 44; it++) {
    const mid = 0.5 * (lo + hi);
    if ((f(mid) - level) * fa <= 0) hi = mid;
    else lo = mid;
  }
  return 0.5 * (lo + hi);
}

/**
 * Steps span-by-span across sorted `knots`, refines every local minimum and maximum between
 * neighbours (including near span corners), and finds crossings and extremes from those points.
 * @param {(x: number) => number} f
 * @param {readonly number[]} knots
 * @param {number} [steps] samples a span; the default sees a dip of 0.01 key anywhere in it
 * @returns {CurveAnalysis}
 */
export function analyzeCurve(f, knots, steps = 128) {
  /** @type {CurvePoint[]} */
  const raw = [];
  let [prevX, prevY] = [NaN, 0];
  for (let s = 0; s < knots.length - 1; s++) {
    const [a, b] = [knots[s] ?? 0, knots[s + 1] ?? 0];
    if (b <= a) continue;
    const xs = Array.from({ length: steps + 1 }, (_, i) => (i === 0 ? a : i === steps ? b : a + (i / steps) * (b - a)));
    const ys = xs.map((x, i) => (i === 0 && x === prevX ? prevY : f(x)));
    for (let i = 0; i <= steps; i++) raw.push({ x: xs[i] ?? a, y: ys[i] ?? 0 });
    [prevX, prevY] = [b, ys[steps] ?? 0];
    for (let i = 1; i < steps; i++) {
      const [y0, y1, y2] = [ys[i - 1] ?? 0, ys[i] ?? 0, ys[i + 1] ?? 0];
      if (y1 <= y0 && y1 <= y2 && (y1 < y0 || y1 < y2)) raw.push(refineExtremum(f, xs[i - 1] ?? a, xs[i + 1] ?? b, false));
      if (y1 >= y0 && y1 >= y2 && (y1 > y0 || y1 > y2)) raw.push(refineExtremum(f, xs[i - 1] ?? a, xs[i + 1] ?? b, true));
    }
    const eps = 1e-6 * (b - a);
    const [yL, y0, y1] = [f(a + eps), ys[0] ?? 0, ys[1] ?? 0];
    if (y0 <= y1 && yL < y0) raw.push(refineExtremum(f, a, xs[1] ?? b, false));
    else if (y0 >= y1 && yL > y0) raw.push(refineExtremum(f, a, xs[1] ?? b, true));
    const [yR, yNm1, yN] = [f(b - eps), ys[steps - 1] ?? 0, ys[steps] ?? 0];
    if (yN <= yNm1 && yR < yN) raw.push(refineExtremum(f, xs[steps - 1] ?? a, b, false));
    else if (yN >= yNm1 && yR > yN) raw.push(refineExtremum(f, xs[steps - 1] ?? a, b, true));
  }
  raw.sort((p, q) => p.x - q.x);
  /** @type {CurvePoint[]} */
  const points = [];
  for (const pt of raw) {
    const last = points[points.length - 1];
    if (!last || pt.x - last.x > 1e-11) points.push(pt);
  }
  return {
    points,
    below(level, periodic = false) {
      /** @type {[number, number][]} */
      const out = [];
      const [firstPt, lastPt] = [points[0], points[points.length - 1]];
      if (!firstPt || !lastPt) return out;
      let inBand = firstPt.y <= level;
      let start = firstPt.x;
      for (let i = 1; i < points.length; i++) {
        const [p0, p1] = [points[i - 1], points[i]];
        if (!p0 || !p1) continue;
        const nowIn = p1.y <= level;
        if (inBand && !nowIn) {
          out.push([start, bisectLevel(f, p0.x, p1.x, p0.y - level, level)]);
          inBand = false;
        } else if (!inBand && nowIn) {
          start = bisectLevel(f, p0.x, p1.x, p0.y - level, level);
          inBand = true;
        }
      }
      if (inBand) out.push([start, lastPt.x]);
      if (periodic && out.length >= 2) {
        const [first, last] = [out[0], out[out.length - 1]];
        if (first && last && Math.abs(first[0] - firstPt.x) <= 1e-9 && Math.abs(last[1] - lastPt.x) <= 1e-9) {
          out[out.length - 1] = [last[0], last[1] + (first[1] - firstPt.x)];
          out.shift();
        }
      }
      return out;
    },
    minimaIn(lo, hi) {
      /** @type {CurvePoint[]} */
      const out = [];
      for (let i = 1; i < points.length - 1; i++) {
        const [prev, cur, next] = [points[i - 1], points[i], points[i + 1]];
        if (prev && cur && next && cur.x > lo + 1e-9 && cur.x < hi - 1e-9 && cur.y <= prev.y && cur.y <= next.y && (cur.y < prev.y || cur.y < next.y)) {
          out.push(cur);
        }
      }
      return out;
    },
    maxIn(lo, hi) {
      let best = { x: lo, y: -Infinity };
      for (const pt of points) if (pt.x >= lo - 1e-9 && pt.x <= hi + 1e-9 && pt.y > best.y) best = pt;
      return best;
    },
  };
}

/** @param {number} duration @param {number} attackKeys @param {number} attackDt @param {number} loopKeys @param {number} startPhase @param {number} loopRate */
function strikeKnots(duration, attackKeys, attackDt, loopKeys, startPhase, loopRate) {
  const raw = [0, duration];
  for (let k = 1; k < attackKeys - 1; k++) raw.push(k * attackDt);
  if (loopRate > 0) {
    for (let n = Math.floor(startPhase * loopKeys) + 1; n < Math.ceil((startPhase + loopRate * duration) * loopKeys); n++) {
      const t = (n / loopKeys - startPhase) / loopRate;
      if (t > 1e-9 && t < duration - 1e-9) raw.push(t);
    }
  }
  raw.sort((a, b) => a - b);
  return raw.filter((t, i) => i === 0 || t - (raw[i - 1] ?? 0) > 1e-9);
}

/**
 * Reads a baked figure GLB back through the same skeleton, clip, overlay, and ground-fit rules as
 * core/src/actors/{figure,compose,layers}.rs.
 * @param {Uint8Array} glbBytes
 * @returns {DecodedFigure}
 */
export function readFigureBack(glbBytes) {
  const parsed = readGlb(glbBytes);
  const { json, nodes, parent, clips } = parsed;
  const scene = json.scenes?.[json.scene ?? 0];
  if (!scene) throw new Error('figure GLB has no default scene');
  const morkRaw = /** @type {Record<string, unknown> | undefined} */ (scene.extras?.mork);
  if (!morkRaw || typeof morkRaw !== 'object') throw new Error('figure GLB lacks scene.extras.mork');
  const extras = /** @type {FigureExtrasMork} */ (/** @type {unknown} */ (morkRaw));

  const skin = json.skins?.[0];
  if (!skin) throw new Error('figure GLB has no skin');
  const jointSet = new Set(skin.joints);
  /** @type {number[]} */
  const roots = [];
  for (const jn of skin.joints) {
    const p = parent.get(jn);
    if (p === undefined || !jointSet.has(p)) roots.push(jn);
  }
  if (roots.length !== 1) throw new Error(`figure GLB needs 1 root joint, found ${roots.length}`);

  /** @type {number[]} */
  const orderedNodes = [];
  const queue = [roots[0] ?? 0];
  while (queue.length > 0) {
    const cur = queue.shift();
    if (cur === undefined) break;
    orderedNodes.push(cur);
    for (const child of nodes[cur]?.children ?? []) {
      if (jointSet.has(child)) queue.push(child);
    }
  }
  if (orderedNodes.length !== skin.joints.length) {
    throw new Error(`ordered ${orderedNodes.length} joints of ${skin.joints.length}`);
  }

  /** @type {Map<number, number>} */
  const boneOfNode = new Map();
  /** @type {string[]} */
  const bones = [];
  /** @type {Map<string, number>} */
  const boneIndex = new Map();
  /** @type {number[]} */
  const parents = [];
  /** @type {Quat[]} */
  const qWorld = [];
  /** @type {Vec3[]} */
  const heads = [];

  for (let b = 0; b < orderedNodes.length; b++) {
    const nIdx = orderedNodes[b] ?? 0;
    const node = nodes[nIdx];
    if (!node?.name) throw new Error(`joint node ${nIdx} has no name`);
    boneOfNode.set(nIdx, b);
    bones.push(node.name);
    boneIndex.set(node.name, b);
    const pNode = parent.get(nIdx);
    const pBone = pNode !== undefined ? (boneOfNode.get(pNode) ?? -1) : -1;
    parents.push(pBone);
    const tLocal = asVec3([...(node.translation ?? [0, 0, 0])]);
    const qRest = asQuat([...(node.rotation ?? [0, 0, 0, 1])]);
    if (pBone < 0) {
      qWorld.push(qRest);
      heads.push(tLocal);
    } else {
      const pw = qWorld[pBone] ?? ID;
      const ph = heads[pBone] ?? [0, 0, 0];
      qWorld.push(qnorm(qmul(pw, qRest)));
      heads.push(add(ph, qrot(pw, tLocal)));
    }
  }

  /** @type {number[]} */
  const boneOfSkinSlot = skin.joints.map((nIdx) => {
    const b = boneOfNode.get(nIdx);
    if (b === undefined) throw new Error(`skin joint node ${nIdx} unmapped`);
    return b;
  });

  const prim = json.meshes?.[0]?.primitives?.[0];
  if (!prim) throw new Error('figure GLB has no mesh primitive');
  const posAcc = prim.attributes.POSITION;
  const jointsAcc = prim.attributes.JOINTS_0;
  const weightsAcc = prim.attributes.WEIGHTS_0;
  if (posAcc === undefined || jointsAcc === undefined || weightsAcc === undefined) {
    throw new Error('figure GLB lacks POSITION, JOINTS_0, or WEIGHTS_0');
  }
  const positions = parsed.accessorVectors(posAcc).map(asVec3);
  const jointRows = parsed.accessorVectors(jointsAcc);
  const weightRows = parsed.accessorVectors(weightsAcc);
  if (jointRows.length !== positions.length || weightRows.length !== positions.length) {
    throw new Error('figure GLB vertex attributes differ in count');
  }
  /** @type {Vec3[][]} */
  const vertsByBone = bones.map(() => []);
  for (let i = 0; i < positions.length; i++) {
    const jRow = jointRows[i];
    const wRow = weightRows[i];
    const pos = positions[i];
    if (!jRow || !wRow || !pos || jRow.length < 4 || wRow.length < 4) {
      throw new Error(`vertex ${i} has incomplete JOINTS_0 or WEIGHTS_0`);
    }
    let chosenSlot = -1;
    let chosenWeight = 0;
    for (let slot = 0; slot < 4; slot++) {
      const w = wRow[slot] ?? NaN;
      if (!Number.isFinite(w)) throw new Error(`vertex ${i} has non-finite WEIGHTS_0`);
      const j = jRow[slot] ?? -1;
      if (!Number.isInteger(j) || j < 0 || j >= boneOfSkinSlot.length) {
        throw new Error(`vertex ${i} joint index ${j} is out of range for ${boneOfSkinSlot.length} skin joints`);
      }
      if (w !== 0) {
        if (chosenSlot >= 0) throw new Error(`vertex ${i} has weights on more than one joint`);
        chosenSlot = slot;
        chosenWeight = w;
      }
    }
    if (chosenSlot < 0) throw new Error(`vertex ${i} has no non-zero joint weight`);
    if (Math.abs(chosenWeight - 1) > TOL) {
      throw new Error(`vertex ${i} has joint weight ${chosenWeight}, expected 1.0 within ${TOL}`);
    }
    const b = boneOfSkinSlot[jRow[chosenSlot] ?? -1];
    if (b === undefined) throw new Error(`vertex ${i} has unmapped skin joint`);
    vertsByBone[b]?.push(pos);
  }
  const uniqueVertsByBone = vertsByBone.map(dedupVec3);

  /** @type {Extent[]} */
  const extents = extras.groundBones.map((name) => {
    const b = boneIndex.get(name);
    if (b === undefined) throw new Error(`unknown ground bone ${name}`);
    const verts = vertsByBone[b] ?? [];
    if (verts.length === 0) throw new Error(`ground bone ${name} has no vertices`);
    /** @type {[number, number, number]} */
    const min = [Infinity, Infinity, Infinity];
    /** @type {[number, number, number]} */
    const max = [-Infinity, -Infinity, -Infinity];
    for (const v of verts) {
      for (let a = 0; a < 3; a++) {
        const c = v[a] ?? 0;
        if (c < (min[a] ?? 0)) min[a] = c;
        if (c > (max[a] ?? 0)) max[a] = c;
      }
    }
    return { bone: b, min, max };
  });

  /**
   * @param {string} clipName
   */
  const decodeRawClip = (clipName) => {
    const chs = clips.get(clipName);
    if (!chs || chs.length === 0) throw new Error(`figure GLB lacks clip ${clipName}`);
    /** @type {(Quat[] | null)[]} */
    const rots = bones.map(() => null);
    /** @type {Vec3[] | null} */
    let rootTr = null;
    /** @type {number[] | null} */
    let refTimes = null;
    let dt = 0;

    for (const ch of chs) {
      const b = boneOfNode.get(ch.node);
      if (b === undefined) throw new Error(`clip ${clipName} targets non-joint node ${ch.node}`);
      const times = ch.times();
      if (times.length < 2) throw new Error(`clip ${clipName} has fewer than 2 keys`);
      if (times.some((t) => !Number.isFinite(t))) throw new Error(`clip ${clipName} has non-finite timestamp`);
      if (refTimes === null) {
        if (Math.abs(times[0] ?? 0) > TOL) throw new Error(`clip ${clipName} does not start at 0`);
        dt = ((times[times.length - 1] ?? 0) - (times[0] ?? 0)) / (times.length - 1);
        if (!Number.isFinite(dt) || dt < KEY_DT_MIN || dt > KEY_DT_MAX) {
          throw new Error(`clip ${clipName} key interval ${dt} is outside 1e-3..=10`);
        }
        for (let k = 0; k < times.length; k++) {
          if (k > 0 && (times[k] ?? 0) <= (times[k - 1] ?? 0)) {
            throw new Error(`clip ${clipName} key ${k} is not strictly rising`);
          }
          if (Math.abs((times[k] ?? 0) - k * dt) > TOL) {
            throw new Error(`clip ${clipName} key ${k} is not uniform`);
          }
        }
        refTimes = times;
      } else {
        if (times.length !== refTimes.length) throw new Error(`clip ${clipName} channel key count mismatch`);
        for (let k = 0; k < times.length; k++) {
          const got = times[k] ?? 0;
          const want = refTimes[k] ?? 0;
          if (Math.abs(got - want) > TOL) {
            throw new Error(`clip ${clipName} key ${k} time ${got} differs from clip clock ${want}`);
          }
        }
      }
      if (ch.path === 'rotation') {
        const pBone = parents[b] ?? -1;
        const qParent = pBone < 0 ? ID : (qWorld[pBone] ?? ID);
        const qSelfInv = qinv(qWorld[b] ?? ID);
        rots[b] = ch.values().map((v) => qnorm(qmul(qmul(qParent, asQuat(v)), qSelfInv)));
      } else if (ch.path === 'translation') {
        if (b !== 0) throw new Error(`clip ${clipName} translates non-root joint ${bones[b]}`);
        rootTr = ch.values().map(asVec3);
      } else {
        throw new Error(`clip ${clipName} has unsupported path ${ch.path}`);
      }
    }
    if (refTimes === null) throw new Error(`clip ${clipName} has no clock`);
    return { keys: refTimes.length, dt, rots, rootTr };
  };

  /**
   * @param {string} clipName
   * @param {number} spanSeconds
   * @returns {LoopClip}
   */
  const decodeLoop = (clipName, spanSeconds) => {
    const raw = decodeRawClip(clipName);
    const last = raw.keys - 1;
    let maxSeamAngleRad = 0;
    for (const ch of raw.rots) {
      if (!ch) continue;
      const q0 = ch[0] ?? ID;
      const qL = ch[last] ?? ID;
      const d = Math.abs(q0[0] * qL[0] + q0[1] * qL[1] + q0[2] * qL[2] + q0[3] * qL[3]);
      const ang = 2 * Math.acos(clamp(d, 0, 1));
      if (ang > maxSeamAngleRad) maxSeamAngleRad = ang;
    }
    let maxSeamRootM = 0;
    if (raw.rootTr) {
      const t0 = raw.rootTr[0] ?? [0, 0, 0];
      const tL = raw.rootTr[last] ?? [0, 0, 0];
      for (let a = 0; a < 3; a++) {
        const diff = Math.abs((tL[a] ?? 0) - (t0[a] ?? 0));
        if (diff > maxSeamRootM) maxSeamRootM = diff;
      }
    }
    const spanOk = Math.abs(spanSeconds - raw.keys * raw.dt) <= TOL;
    const duplicateSeam = !spanOk || (maxSeamAngleRad <= TOL && maxSeamRootM <= TOL);

    const restRoot = heads[0] ?? [0, 0, 0];
    /** @type {LoopFrame[]} */
    const frames = [];
    for (let k = 0; k < raw.keys; k++) {
      /** @type {Quat[]} */
      const quat = bones.map((_, b) => raw.rots[b]?.[k] ?? ID);
      const mat = quat.map(quatToMat);
      const t = raw.rootTr?.[k];
      /** @type {Vec3} */
      const root = t ? sub(t, restRoot) : [0, 0, 0];
      frames.push({ root, quat, mat });
    }
    return {
      keys: raw.keys,
      dt: raw.dt,
      span: spanSeconds,
      frames,
      duplicateSeam,
      seamAngleDeg: maxSeamAngleRad * DEG,
      seamRootMm: mm(maxSeamRootM),
    };
  };

  /**
   * @param {string} clipName
   * @param {number} releaseSeconds
   * @param {readonly string[]} freedBones
   * @returns {OverlayClip}
   */
  const decodeOverlay = (clipName, releaseSeconds, freedBones) => {
    const raw = decodeRawClip(clipName);
    const duration = (raw.keys - 1) * raw.dt;
    const releaseValid =
      Number.isFinite(releaseSeconds) &&
      ((freedBones.length === 0 && releaseSeconds === 0) || (releaseSeconds >= 1e-3 && releaseSeconds <= duration));
    if (!releaseValid) throw new Error(`clip ${clipName} release seconds ${releaseSeconds} is invalid`);
    const walkBlend = bones.map(() => false);
    for (const name of freedBones) {
      const b = boneIndex.get(name);
      if (b === undefined) throw new Error(`clip ${clipName} freed bone ${name} unknown`);
      walkBlend[b] = true;
    }
    const restRoot = heads[0] ?? [0, 0, 0];
    const last = raw.keys - 1;
    /** @type {OverlayFrame[]} */
    const frames = [];
    for (let k = 0; k < raw.keys; k++) {
      const present = bones.map((_, b) => raw.rots[b] !== null || (walkBlend[b] ?? false));
      const rotations = bones.map((_, b) => raw.rots[b]?.[k] ?? ID);
      const walkBlendWeight =
        releaseSeconds > 0 ? clamp(1 - (Math.min(k, last - k) * raw.dt) / releaseSeconds, 0, 1) : 1;
      const tr = raw.rootTr?.[k];
      let dropMetres = 0;
      if (tr) {
        const dx = tr[0] - restRoot[0];
        const dz = tr[2] - restRoot[2];
        if (Math.abs(dx) > TOL || Math.abs(dz) > TOL) {
          throw new Error(
            `clip ${clipName} key ${k} moves root sideways or ahead by (${dx.toFixed(6)}, ${dz.toFixed(6)}) m from rest`,
          );
        }
        dropMetres = restRoot[1] - tr[1];
      }
      frames.push({ present, rotations, walkBlendWeight, dropMetres });
    }
    return { keys: raw.keys, dt: raw.dt, duration, walkBlend, frames };
  };

  const idle = decodeLoop('idle', extras.clips.idle.spanSeconds);
  const walk = decodeLoop('walk', extras.clips.walk.spanSeconds);
  const attack = decodeOverlay('attack', extras.attackReleaseSeconds, extras.attackFreedBones);
  const flinch = decodeOverlay('flinch', extras.flinchReleaseSeconds, extras.flinchFreedBones);

  /** @type {DecodedLowerBody | null} */
  let lowerBody = null;
  if (extras.lowerBody !== undefined) {
    const lb = extras.lowerBody;
    if (!Number.isFinite(lb.yawLimitDeg) || lb.yawLimitDeg < TOL || lb.yawLimitDeg > LIMIT.lowerBodyMaxYawDeg) {
      throw new Error(`extras.mork.lowerBody.yawLimitDeg ${lb.yawLimitDeg} outside (${TOL}, ${LIMIT.lowerBodyMaxYawDeg}]`);
    }
    if (!Array.isArray(lb.spine) || lb.spine.length === 0) {
      throw new Error('extras.mork.lowerBody.spine must not be empty');
    }
    /** @type {Set<number>} */
    const seen = new Set();
    /** @type {{ bone: number, share: number }[]} */
    const spine = [];
    let prev = -1;
    let sum = 0;
    for (const entry of lb.spine) {
      const b = boneIndex.get(entry.bone);
      if (b === undefined) throw new Error(`extras.mork.lowerBody.spine names unknown bone ${entry.bone}`);
      if (seen.has(b)) throw new Error(`extras.mork.lowerBody.spine lists ${entry.bone} more than once`);
      seen.add(b);
      if ((parents[b] ?? -1) < 0) throw new Error(`extras.mork.lowerBody.spine must not list root bone ${entry.bone}`);
      if (prev >= 0) {
        let cur = parents[b] ?? -1;
        let ok = false;
        while (cur >= 0) {
          if (cur === prev) {
            ok = true;
            break;
          }
          cur = parents[cur] ?? -1;
        }
        if (!ok) throw new Error(`extras.mork.lowerBody.spine bone ${entry.bone} is not a descendant of ${bones[prev]}`);
      }
      if (!Number.isFinite(entry.share) || entry.share <= 0 || entry.share > 1 + TOL) {
        throw new Error(`extras.mork.lowerBody.spine bone ${entry.bone} share ${entry.share} outside (0, 1]`);
      }
      if (lb.yawLimitDeg * entry.share > LIMIT.lowerBodyMaxJointTwistDeg + TOL) {
        throw new Error(
          `extras.mork.lowerBody.spine bone ${entry.bone} twist ${(lb.yawLimitDeg * entry.share).toFixed(2)} deg exceeds ${LIMIT.lowerBodyMaxJointTwistDeg} deg`,
        );
      }
      sum += entry.share;
      prev = b;
      spine.push({ bone: b, share: entry.share });
    }
    if (Math.abs(sum - 1) > TOL) {
      throw new Error(`extras.mork.lowerBody.spine shares sum to ${sum}, expected 1.0`);
    }
    lowerBody = { yawLimitRad: lb.yawLimitDeg * RAD, spine };
  }

  /**
   * @param {LoopClip} clip
   * @param {number} cursor
   * @returns {{ root: Vec3, rot: Mat3[] }}
   */
  const sampleLoop = (clip, cursor) => {
    const n = clip.frames.length;
    const phase = ((cursor % 1) + 1) % 1;
    const u = phase * n;
    const i = Math.floor(u) % n;
    const j = (i + 1) % n;
    const w = u - Math.floor(u);
    const a = clip.frames[i];
    const b = clip.frames[j];
    if (!a || !b) throw new Error('empty loop clip');
    if (w === 0) return { root: [...a.root], rot: [...a.mat] };
    /** @type {Vec3} */
    const root = [
      a.root[0] + (b.root[0] - a.root[0]) * w,
      a.root[1] + (b.root[1] - a.root[1]) * w,
      a.root[2] + (b.root[2] - a.root[2]) * w,
    ];
    const rot = a.quat.map((qa, idx) => quatToMat(slerp(qa, b.quat[idx] ?? ID, w)));
    return { root, rot };
  };

  /**
   * @param {{ root: Vec3, rot: Mat3[] }} a
   * @param {{ root: Vec3, rot: Mat3[] }} b
   * @param {number} t
   * @returns {{ root: Vec3, rot: Mat3[] }}
   */
  const blendPoses = (a, b, t) => {
    if (t <= 0) return a;
    if (t >= 1) return b;
    /** @type {Vec3} */
    const root = [
      a.root[0] * (1 - t) + b.root[0] * t,
      a.root[1] * (1 - t) + b.root[1] * t,
      a.root[2] * (1 - t) + b.root[2] * t,
    ];
    const rot = a.rot.map((ra, idx) => quatToMat(slerp(matToQuat(ra), matToQuat(b.rot[idx] ?? IDENTITY), t)));
    return { root, rot };
  };

  /**
   * @param {OverlayClip} clip
   * @param {{ root: Vec3, rot: Mat3[] }} pose
   * @param {number} time
   * @returns {number}
   */
  const applyOverlayRotations = (clip, pose, time) => {
    const u = clamp(time / clip.duration, 0, 1) * (clip.frames.length - 1);
    const i = Math.floor(u);
    const w = u - i;
    const a = clip.frames[i];
    const b = w !== 0 ? clip.frames[i + 1] : undefined;
    if (!a) return 0;
    const walkWeight = b ? a.walkBlendWeight + (b.walkBlendWeight - a.walkBlendWeight) * w : a.walkBlendWeight;
    const drop = b ? a.dropMetres + (b.dropMetres - a.dropMetres) * w : a.dropMetres;
    for (let bone = 0; bone < pose.rot.length; bone++) {
      if (!(a.present[bone] || (b?.present[bone] ?? false))) continue;
      const rot = b ? slerp(a.rotations[bone] ?? ID, b.rotations[bone] ?? ID, w) : (a.rotations[bone] ?? ID);
      const cur = pose.rot[bone] ?? IDENTITY;
      const base =
        clip.walkBlend[bone] && walkWeight < 1
          ? walkWeight <= 0
            ? IDENTITY
            : quatToMat(slerp(ID, matToQuat(cur), walkWeight))
          : cur;
      pose.rot[bone] = mulMM(base, quatToMat(rot));
    }
    return drop;
  };

  /**
   * @param {number} rad
   * @returns {Mat3}
   */
  const rotYRad = (rad) => {
    const s = Math.sin(rad);
    const c = Math.cos(rad);
    return [c, 0, s, 0, 1, 0, -s, 0, c];
  };

  /**
   * @param {Mat3} m
   * @returns {Mat3}
   */
  const transposeM = (m) => [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]];

  /**
   * @param {readonly Mat3[]} rot
   * @param {number} bone
   * @returns {Mat3}
   */
  const frameTurn = (rot, bone) => {
    let t = rot[bone] ?? IDENTITY;
    let p = parents[bone] ?? -1;
    while (p >= 0) {
      t = mulMM(rot[p] ?? IDENTITY, t);
      p = parents[p] ?? -1;
    }
    return t;
  };

  /**
   * @param {{ speed?: number, cursor?: number, idleTime?: number, attack?: number | null, flinch?: number | null, lowerBodyTurn?: number }} [opts]
   */
  const compose = (opts = {}) => {
    const speed = opts.speed ?? 0;
    const cursor = opts.cursor ?? 0;
    const idleTime = opts.idleTime ?? 0;
    const attackTime = opts.attack ?? null;
    const flinchTime = opts.flinch ?? null;
    const lowerBodyTurn = opts.lowerBodyTurn ?? 0;
    let pose;
    if (speed <= 0) {
      pose = sampleLoop(idle, idleTime / idle.span);
    } else {
      const idleWeight = clamp(1 - speed / extras.idleBlendSpeed, 0, 1);
      const walkPose = sampleLoop(walk, cursor);
      pose = idleWeight > 0 ? blendPoses(walkPose, sampleLoop(idle, idleTime / idle.span), idleWeight) : walkPose;
    }
    let drop = 0;
    if (attackTime !== null && attackTime <= attack.duration) {
      drop += applyOverlayRotations(attack, pose, attackTime);
    }
    if (flinchTime !== null && flinchTime <= flinch.duration) {
      drop += applyOverlayRotations(flinch, pose, flinchTime);
    }
    const ground = groundOffset(heads, parents, extents, pose.rot) - drop;
    /** @type {Vec3} */
    let root = [pose.root[0], ground, pose.root[2]];
    if (lowerBodyTurn !== 0 && lowerBody !== null) {
      const tau = 2 * Math.PI;
      const a = (((lowerBodyTurn + Math.PI) % tau) + tau) % tau - Math.PI;
      const turn = rotYRad(a);
      const head0 = heads[0] ?? [0, 0, 0];
      const moved = mulMV(turn, [head0[0] + root[0], 0, head0[2] + root[2]]);
      root = [moved[0] - head0[0], root[1], moved[2] - head0[2]];
      pose.rot[0] = mulMM(turn, pose.rot[0] ?? IDENTITY);
      const mag = Math.abs(a);
      const unwindMag = Math.min(mag, lowerBody.yawLimitRad, Math.max(0, Math.PI - mag));
      const unwind = a < 0 ? -unwindMag : unwindMag;
      if (unwind !== 0) {
        for (const share of lowerBody.spine) {
          const p = parents[share.bone] ?? -1;
          const pWorld = frameTurn(pose.rot, p);
          const back = rotYRad(-unwind * share.share);
          const local = mulMM(transposeM(pWorld), mulMM(back, pWorld));
          pose.rot[share.bone] = mulMM(local, pose.rot[share.bone] ?? IDENTITY);
        }
      }
    }
    const x = fk(heads, parents, root, pose.rot);
    return { root, rot: pose.rot, x };
  };

  return {
    bones,
    boneIndex,
    parents,
    heads,
    extents,
    vertsByBone,
    uniqueVertsByBone,
    extras,
    lowerBody,
    idle,
    walk,
    attack,
    flinch,
    compose,
  };
}

/**
 * Checks a baked figure GLB against every standing geometry, motion, foot, and layer rule.
 * Returns every margin row and every failure message.
 * @param {Uint8Array} glbBytes
 * @param {FigureCheckSpec} spec
 * @returns {CheckReport}
 */
export function checkBakedFigure(glbBytes, spec) {
  const fig = readFigureBack(glbBytes);
  /** @type {MarginRow[]} */
  const rows = [];
  /** @type {string[]} */
  const failures = [];
  let worstDistanceMarginMm = Infinity;

  /**
   * @param {string} name
   * @param {string} measured
   * @param {string} limit
   * @param {string} margin
   * @param {boolean} ok
   * @param {string} failMsg
   * @param {number} [distanceMarginMm]
   */
  const record = (name, measured, limit, margin, ok, failMsg, distanceMarginMm) => {
    rows.push({ name, measured, limit, margin, ok });
    if (distanceMarginMm !== undefined && distanceMarginMm < worstDistanceMarginMm) {
      worstDistanceMarginMm = distanceMarginMm;
    }
    if (!ok) failures.push(failMsg);
  };

  /**
   * @param {{ x: Xform[] }} pose
   * @param {string} boneName
   * @returns {Vec3[]}
   */
  const posedUnique = (pose, boneName) => {
    const b = fig.boneIndex.get(boneName);
    if (b === undefined) throw new Error(`missing bone ${boneName}`);
    const xf = pose.x[b];
    if (!xf) throw new Error(`missing xform ${boneName}`);
    return (fig.uniqueVertsByBone[b] ?? []).map((v) => applyXform(xf, v));
  };

  /**
   * @param {{ x: Xform[] }} pose
   * @param {string} boneName
   * @returns {Vec3}
   */
  const posedHead = (pose, boneName) => {
    const b = fig.boneIndex.get(boneName);
    if (b === undefined) throw new Error(`missing bone ${boneName}`);
    const xf = pose.x[b];
    const head = fig.heads[b];
    if (!xf || !head) throw new Error(`missing bone head ${boneName}`);
    return applyXform(xf, head);
  };

  // 1. Loop seam check (no duplicated terminal key on idle or walk).
  for (const [label, clip] of /** @type {const} */ ([['idle', fig.idle], ['walk', fig.walk]])) {
    const ok = !clip.duplicateSeam;
    const expectedSpan = clip.keys * clip.dt;
    const spanErrMs = Math.abs(clip.span - expectedSpan) * 1000;
    record(
      `loop seam (${label})`,
      `${clip.seamAngleDeg.toFixed(2)} deg, ${clip.seamRootMm.toFixed(2)} mm`,
      'distinct seam & span=N*dt',
      ok ? `span err ${spanErrMs.toFixed(3)} ms` : 'DUPLICATE / SPAN',
      ok,
      `${label} loop seam failed (duplicateSeam=${clip.duplicateSeam}, angle=${clip.seamAngleDeg.toFixed(4)} deg, root=${clip.seamRootMm.toFixed(3)} mm, span err=${spanErrMs.toFixed(3)} ms)`,
    );
  }

  // 2. Rest pose corners against independent UAL idle[0] + ground lift.
  {
    const stand = fig.compose({});
    const lift = stand.root[1];
    let worst = 0;
    let worstBone = '';
    for (const boneName of fig.bones) {
      const expected = (spec.expectedRestCorners[boneName] ?? []).map(
        (c) => /** @type {Vec3} */ ([c[0], c[1] + lift, c[2]]),
      );
      const actual = posedUnique(stand, boneName);
      for (const v of actual) {
        let best = Infinity;
        for (const c of expected) {
          const d = len(sub(c, v));
          if (d < best) best = d;
        }
        if (best > worst) {
          worst = best;
          worstBone = boneName;
        }
      }
      for (const c of expected) {
        let best = Infinity;
        for (const v of actual) {
          const d = len(sub(c, v));
          if (d < best) best = d;
        }
        if (best > worst) {
          worst = best;
          worstBone = boneName;
        }
      }
    }
    const worstMm = mm(worst);
    const margin = LIMIT.restMm - worstMm;
    record(
      'rest corners',
      `${worstMm.toFixed(3)} mm (${worstBone || 'all'})`,
      `<= ${LIMIT.restMm.toFixed(1)} mm`,
      `${margin >= 0 ? '+' : ''}${margin.toFixed(3)} mm`,
      worstMm <= LIMIT.restMm,
      `rest corner mismatch ${worstMm.toFixed(3)} mm on ${worstBone} (limit ${LIMIT.restMm} mm)`,
      margin,
    );
  }

  // 3. Knee bend side, ankle correction step vs hip, and knee speed vs hip between keys.
  {
    const walkKeys = fig.walk.keys;
    const rawWalk = spec.uncorrectedWalk;
    /**
     * @param {number} j
     */
    const uncorrectedPose = (j) => {
      const i = Math.floor(j / SUB) % rawWalk.length;
      const ni = (i + 1) % rawWalk.length;
      const t = (j % SUB) / SUB;
      const a = rawWalk[i];
      const b = rawWalk[ni];
      if (!a || !b) throw new Error('missing uncorrected walk frame');
      const rootA = sub(a.p[fig.bones[0] ?? ''] ?? [0, 0, 0], fig.heads[0] ?? [0, 0, 0]);
      const rootB = sub(b.p[fig.bones[0] ?? ''] ?? [0, 0, 0], fig.heads[0] ?? [0, 0, 0]);
      /** @type {Vec3} */
      const root = [
        rootA[0] + (rootB[0] - rootA[0]) * t,
        rootA[1] + (rootB[1] - rootA[1]) * t,
        rootA[2] + (rootB[2] - rootA[2]) * t,
      ];
      /** @type {Mat3[]} */
      const rots = fig.bones.map((name, idx) => {
        const pBone = fig.parents[idx] ?? -1;
        const qParent = pBone < 0 ? ID : (spec.restWorldRot[fig.bones[pBone] ?? ''] ?? ID);
        const qSelfInv = qinv(spec.restWorldRot[name] ?? ID);
        const qa = qnorm(qmul(qmul(qParent, pBone < 0 ? (a.w[name] ?? ID) : (a.q[name] ?? ID)), qSelfInv));
        const qb = qnorm(qmul(qmul(qParent, pBone < 0 ? (b.w[name] ?? ID) : (b.q[name] ?? ID)), qSelfInv));
        return quatToMat(t > 0 ? slerp(qa, qb, t) : qa);
      });
      return { x: fk(fig.heads, fig.parents, root, rots) };
    };

    for (const leg of spec.legs) {
      const thighIdx = fig.boneIndex.get(leg.thigh);
      if (thighIdx === undefined) throw new Error(`missing leg thigh ${leg.thigh}`);
      let minSide = Infinity;
      let allFinite = true;
      /** @type {Vec3[]} */
      const ankShares = [];
      /** @type {Vec3[]} */
      const kneeRelHip = [];
      for (let j = 0; j < walkKeys * SUB; j++) {
        const pose = fig.compose({ speed: 0.9, cursor: j / SUB / walkKeys });
        for (const xf of pose.x) {
          for (const c of xf.r) if (!Number.isFinite(c)) allFinite = false;
          for (const c of xf.t) if (!Number.isFinite(c)) allFinite = false;
        }
        const H = posedHead(pose, leg.thigh);
        const K = posedHead(pose, leg.calf);
        const A = posedHead(pose, leg.foot);
        const u = unit(sub(A, H));
        const kh = sub(K, H);
        const p = sub(kh, scale(u, dot(kh, u)));
        const thighXf = pose.x[thighIdx];
        if (!thighXf) throw new Error('missing thigh xform');
        const h = mulMV(thighXf.r, leg.hingeRest);
        const kept = dot(unit(p), unit(cross(u, h)));
        if (kept < minSide) minSide = kept;
        const orig = uncorrectedPose(j);
        const origRel = sub(posedHead(orig, leg.foot), posedHead(orig, leg.thigh));
        ankShares.push(sub(sub(A, H), origRel));
        kneeRelHip.push(kh);
      }
      let maxAnkStep = 0;
      let maxAnkKey = 0;
      let maxKneeSpeed = 0;
      let maxKneeKey = 0;
      for (let j = 0; j < ankShares.length; j++) {
        const nj = (j + 1) % ankShares.length;
        const da = len(sub(ankShares[nj] ?? [0, 0, 0], ankShares[j] ?? [0, 0, 0])) * SUB;
        if (da > maxAnkStep) {
          maxAnkStep = da;
          maxAnkKey = j / SUB;
        }
        const dk = len(sub(kneeRelHip[nj] ?? [0, 0, 0], kneeRelHip[j] ?? [0, 0, 0])) * SUB;
        if (dk > maxKneeSpeed) {
          maxKneeSpeed = dk;
          maxKneeKey = j / SUB;
        }
      }
      record(
        `knee bend side (${leg.label})`,
        `min cos ${minSide.toFixed(3)}`,
        '> 0',
        `${minSide >= 0 ? '+' : ''}${minSide.toFixed(3)}`,
        allFinite && minSide > 0,
        `${leg.label} knee bends wrong way or non-finite (min cos ${minSide.toFixed(3)})`,
      );
      const ankMm = mm(maxAnkStep);
      const ankMargin = LIMIT.ankleCorrStepMm - ankMm;
      record(
        `ankle corr step (${leg.label})`,
        `${ankMm.toFixed(2)} mm/key @ ${maxAnkKey.toFixed(2)}`,
        `<= ${LIMIT.ankleCorrStepMm.toFixed(1)} mm/key`,
        `${ankMargin >= 0 ? '+' : ''}${ankMargin.toFixed(2)} mm`,
        ankMm <= LIMIT.ankleCorrStepMm,
        `${leg.label} ankle correction step ${ankMm.toFixed(2)} mm/key at key ${maxAnkKey.toFixed(2)} (limit ${LIMIT.ankleCorrStepMm})`,
        ankMargin,
      );
      const kneeMm = mm(maxKneeSpeed);
      const kneeMargin = LIMIT.kneeSpeedMm - kneeMm;
      record(
        `knee speed vs hip (${leg.label})`,
        `${kneeMm.toFixed(2)} mm/key @ ${maxKneeKey.toFixed(2)}`,
        `<= ${LIMIT.kneeSpeedMm.toFixed(1)} mm/key`,
        `${kneeMargin >= 0 ? '+' : ''}${kneeMargin.toFixed(2)} mm`,
        kneeMm <= LIMIT.kneeSpeedMm,
        `${leg.label} knee speed vs hip ${kneeMm.toFixed(2)} mm/key at key ${maxKneeKey.toFixed(2)} (limit ${LIMIT.kneeSpeedMm})`,
        kneeMargin,
      );
    }
  }

  // 4. Planted ball wander & sole gap, plus bisected 30 mm swing checks (leaving, landing, mid-swing).
  {
    const walkKeys = fig.walk.keys;
    const stride = fig.extras.strideMetres;

    for (const leg of spec.legs) {
      const footIdx = fig.boneIndex.get(leg.foot);
      const ballIdx = fig.boneIndex.get(leg.ball);
      if (footIdx === undefined || ballIdx === undefined) throw new Error(`missing foot/ball for ${leg.label}`);
      const ballAllVerts = fig.uniqueVertsByBone[ballIdx] ?? [];
      const footAllVerts = fig.uniqueVertsByBone[footIdx] ?? [];

      // Planted wander & sole gap at 0.9 and 3.0 m/s.
      const [plantFrom, plantTo] = leg.planted;
      let worstPlantedWander = 0;
      let worstPlantedGap = -Infinity;
      let worstGapKey = plantFrom;
      for (const speed of [0.9, 3.0]) {
        /** @type {Vec3[]} */
        const track = [];
        for (let j = plantFrom * SUB; j <= plantTo * SUB; j++) {
          const phase = j / SUB / walkKeys;
          const pose = fig.compose({ speed, cursor: phase });
          const footXf = pose.x[footIdx];
          const ballXf = pose.x[ballIdx];
          if (!footXf || !ballXf) throw new Error('missing foot/ball xform');
          const p = applyXform(footXf, leg.ballRefRest);
          track.push([p[0], p[1], p[2] + phase * stride]);
          let soleY = Infinity;
          for (const v of footAllVerts) {
            const y = applyXform(footXf, v)[1];
            if (y < soleY) soleY = y;
          }
          for (const v of ballAllVerts) {
            const y = applyXform(ballXf, v)[1];
            if (y < soleY) soleY = y;
          }
          if (soleY > worstPlantedGap) {
            worstPlantedGap = soleY;
            worstGapKey = j / SUB;
          }
        }
        const d = spreadXZ(track);
        if (d > worstPlantedWander) worstPlantedWander = d;
      }
      const plantWanderMm = mm(worstPlantedWander);
      const plantWanderMargin = LIMIT.plantedWanderMm - plantWanderMm;
      record(
        `planted ball wander (${leg.label})`,
        `${plantWanderMm.toFixed(2)} mm`,
        `<= ${LIMIT.plantedWanderMm.toFixed(1)} mm`,
        `${plantWanderMargin >= 0 ? '+' : ''}${plantWanderMargin.toFixed(2)} mm`,
        plantWanderMm <= LIMIT.plantedWanderMm,
        `planted ${leg.label} ball wanders ${plantWanderMm.toFixed(2)} mm (limit ${LIMIT.plantedWanderMm})`,
        plantWanderMargin,
      );
      const plantGapMm = mm(worstPlantedGap);
      const plantGapMargin = LIMIT.plantedGapMm - plantGapMm;
      record(
        `planted sole gap (${leg.label})`,
        `${plantGapMm.toFixed(2)} mm @ ${worstGapKey.toFixed(2)}`,
        `<= ${LIMIT.plantedGapMm.toFixed(1)} mm`,
        `${plantGapMargin >= 0 ? '+' : ''}${plantGapMargin.toFixed(2)} mm`,
        plantGapMm <= LIMIT.plantedGapMm,
        `planted ${leg.label} sole hangs ${plantGapMm.toFixed(2)} mm at key ${worstGapKey.toFixed(2)} (limit ${LIMIT.plantedGapMm})`,
        plantGapMargin,
      );

      // Swing stretches and mid-swing clearance via one extrema-aware curve pass over walk keys.
      const swingStart = plantTo;
      const swingEnd = plantFrom + walkKeys;
      const swingLen = swingEnd - swingStart;
      const swingKnots = Array.from({ length: swingLen + 1 }, (_, i) => swingStart + i);

      /** @param {number} k */
      const toeMinY = (k) => {
        const pose = fig.compose({ speed: 0.9, cursor: k / walkKeys });
        const ballXf = pose.x[ballIdx];
        if (!ballXf) throw new Error('missing ball xform');
        let lo = Infinity;
        for (const v of ballAllVerts) {
          const y = applyXform(ballXf, v)[1];
          if (y < lo) lo = y;
        }
        return lo;
      };

      const swingCurve = analyzeCurve(toeMinY, swingKnots);
      const stretches = swingCurve.below(LIMIT.bandM);

      /**
       * Worst horizontal wander of every toe corner while that corner itself is within 30 mm of ground.
       * @param {number} a
       * @param {number} b
       */
      const stretchWanderMm = (a, b) => {
        /** @type {number[]} */
        const subKnots = [a];
        for (let k = Math.floor(a) + 1; k < b; k++) {
          if (k > a + 1e-9 && k < b - 1e-9) subKnots.push(k);
        }
        if (b > a + 1e-9) subKnots.push(b);
        let maxW = 0;
        for (const v of ballAllVerts) {
          const vCurve = analyzeCurve(
            (k) => {
              const ballXf = fig.compose({ speed: 0.9, cursor: k / walkKeys }).x[ballIdx];
              if (!ballXf) throw new Error('missing ball xform');
              return applyXform(ballXf, v)[1];
            },
            subKnots,
            4,
          );
          /** @type {Vec3[]} */
          const pts = [];
          for (const [va, vb] of vCurve.below(LIMIT.bandM)) {
            const n = Math.max(32, Math.ceil((vb - va) * 16));
            for (let i = 0; i <= n; i++) {
              const k = va + (i / n) * (vb - va);
              const phase = k / walkKeys;
              const ballXf = fig.compose({ speed: 0.9, cursor: phase }).x[ballIdx];
              if (!ballXf) throw new Error('missing ball xform');
              const q = applyXform(ballXf, v);
              pts.push([q[0], q[1], q[2] + phase * stride]);
            }
          }
          const d = spreadXZ(pts);
          if (d > maxW) maxW = d;
        }
        return mm(maxW);
      };

      let leavingMm = 0;
      let leavingRange = 'none';
      let landingMm = 0;
      let landingRange = 'none';
      let fullSwingDrag = false;
      let midDipCount = 0;

      for (const [a, b] of stretches) {
        const atStart = Math.abs(a - swingStart) < 1e-6;
        const atEnd = Math.abs(b - swingEnd) < 1e-6;
        if (atStart && atEnd) {
          fullSwingDrag = true;
          leavingMm = Math.max(leavingMm, stretchWanderMm(a, b));
          leavingRange = `[${(a % walkKeys).toFixed(3)}..${(b % walkKeys).toFixed(3)}]`;
        } else if (atStart) {
          const w = stretchWanderMm(a, b);
          if (w >= leavingMm) {
            leavingMm = w;
            leavingRange = `[${(a % walkKeys).toFixed(3)}..${(b % walkKeys).toFixed(3)}]`;
          }
        } else if (atEnd) {
          const w = stretchWanderMm(a, b);
          if (w >= landingMm) {
            landingMm = w;
            landingRange = `[${(a % walkKeys).toFixed(3)}..${(b % walkKeys).toFixed(3)}]`;
          }
        } else {
          midDipCount++;
        }
      }

      const leaveMargin = LIMIT.leavingWanderMm - leavingMm;
      record(
        `leaving toe <=30mm (${leg.label})`,
        `${leavingMm.toFixed(2)} mm ${leavingRange}`,
        `<= ${LIMIT.leavingWanderMm.toFixed(1)} mm`,
        `${leaveMargin >= 0 ? '+' : ''}${leaveMargin.toFixed(2)} mm`,
        !fullSwingDrag && leavingMm <= LIMIT.leavingWanderMm,
        `${leg.label} leaving toe wanders ${leavingMm.toFixed(2)} mm over ${leavingRange} (limit ${LIMIT.leavingWanderMm} mm)`,
        leaveMargin,
      );

      const landMargin = LIMIT.landingWanderMm - landingMm;
      record(
        `landing toe <=30mm (${leg.label})`,
        `${landingMm.toFixed(2)} mm ${landingRange}`,
        `<= ${LIMIT.landingWanderMm.toFixed(1)} mm`,
        `${landMargin >= 0 ? '+' : ''}${landMargin.toFixed(2)} mm`,
        landingMm <= LIMIT.landingWanderMm,
        `${leg.label} landing toe wanders ${landingMm.toFixed(2)} mm over ${landingRange} (limit ${LIMIT.landingWanderMm} mm)`,
        landMargin,
      );

      // Mid-swing clearance: least refined local minimum strictly between leaving and landing,
      // or the top of the arc when there is none.
      const midA =
        stretches.length > 0 && Math.abs((stretches[0]?.[0] ?? 0) - swingStart) < 1e-6
          ? (stretches[0]?.[1] ?? swingStart)
          : swingStart;
      const lastStretch = stretches[stretches.length - 1];
      const midB = lastStretch && Math.abs(lastStretch[1] - swingEnd) < 1e-6 ? lastStretch[0] : swingEnd;

      let midPt;
      if (fullSwingDrag || midB <= midA) {
        midPt = swingCurve.maxIn(swingStart, swingEnd);
      } else {
        const mins = swingCurve.minimaIn(midA, midB);
        midPt =
          mins.length > 0
            ? mins.reduce((best, cur) => (cur.y < best.y ? cur : best))
            : swingCurve.maxIn(midA, midB);
      }
      const midHeightMm = mm(midPt.y);
      const midKey = midPt.x % walkKeys;
      const midMargin = midHeightMm - LIMIT.midSwingMm;
      const midOk = !fullSwingDrag && midDipCount === 0 && midHeightMm > LIMIT.midSwingMm;
      record(
        `mid-swing ball height (${leg.label})`,
        `${midHeightMm.toFixed(2)} mm @ ${midKey.toFixed(2)}`,
        `> ${LIMIT.midSwingMm.toFixed(1)} mm`,
        `${midMargin >= 0 ? '+' : ''}${midMargin.toFixed(2)} mm`,
        midOk,
        `${leg.label} mid-swing ball drops to ${midHeightMm.toFixed(2)} mm at key ${midKey.toFixed(2)} (${midDipCount} dips, must be > ${LIMIT.midSwingMm} mm)`,
        midMargin,
      );
    }
  }

  // 5. Lowest sole across standing (all idle keys), walk, slow blends, strike, and flinch.
  {
    const soleBones = fig.extras.groundBones.map((name) => {
      const idx = fig.boneIndex.get(name);
      if (idx === undefined) throw new Error(`missing ground bone ${name}`);
      return idx;
    });
    let lowestY = Infinity;
    let lowestWhere = '';
    /**
     * @param {{ speed?: number, cursor?: number, idleTime?: number, attack?: number | null, flinch?: number | null }} opts
     * @param {string} where
     */
    const probe = (opts, where) => {
      const pose = fig.compose(opts);
      for (const b of soleBones) {
        const xf = pose.x[b];
        if (!xf) continue;
        for (const v of fig.uniqueVertsByBone[b] ?? []) {
          const y = applyXform(xf, v)[1];
          if (y < lowestY) {
            lowestY = y;
            lowestWhere = where;
          }
        }
      }
    };
    for (let k = 0; k < fig.idle.keys; k++) {
      probe({ idleTime: (k / fig.idle.keys) * fig.idle.span }, `idle key ${k}`);
    }
    for (let j = 0; j < fig.walk.keys * SUB; j++) {
      probe({ speed: 0.9, cursor: j / SUB / fig.walk.keys }, `walk key ${(j / SUB).toFixed(2)}`);
    }
    for (const speed of [0.05, 0.1, 0.15, 0.2, 0.25]) {
      for (let j = 0; j < 80; j++) {
        probe({ speed, cursor: j / 80 }, `blend ${speed} m/s @ ${j}/80`);
      }
    }
    for (let k = 0; k < fig.attack.keys; k++) {
      const t = (k / (fig.attack.keys - 1)) * fig.attack.duration;
      for (let p = 0; p < 8; p++) {
        probe({ idleTime: (p / 8) * fig.idle.span + t, attack: t }, `stand strike key ${k}`);
      }
      for (let p = 0; p < 16; p++) {
        probe({ speed: 0.9, cursor: p / 16, attack: t }, `walk strike key ${k}`);
      }
    }
    for (let k = 0; k < fig.flinch.keys; k++) {
      const t = (k / (fig.flinch.keys - 1)) * fig.flinch.duration;
      for (let p = 0; p < 8; p++) {
        probe({ idleTime: (p / 8) * fig.idle.span + t, flinch: t }, `stand flinch key ${k}`);
      }
      for (let p = 0; p < 8; p++) {
        probe({ speed: 0.9, cursor: p / 8, flinch: t }, `walk flinch key ${k}`);
      }
    }
    const lowMm = mm(lowestY);
    const underMargin = lowMm - LIMIT.underMm;
    record(
      'lowest sole (all poses)',
      `${lowMm.toFixed(2)} mm (${lowestWhere})`,
      `>= ${LIMIT.underMm.toFixed(1)} mm`,
      `${underMargin >= 0 ? '+' : ''}${underMargin.toFixed(2)} mm`,
      lowMm >= LIMIT.underMm,
      `sole dips to ${lowMm.toFixed(2)} mm at ${lowestWhere} (must be >= ${LIMIT.underMm} mm)`,
      underMargin,
    );
  }

  // 6. Overlay boundaries, strike hit timing (never early, <= +1 key late), restart jump, adjacent quat step.
  {
    let maxEndDeg = 0;
    let maxEndDrop = 0;
    let maxWeightErr = 0;
    let worstEndWhere = '';
    for (const [name, clip] of /** @type {const} */ ([['attack', fig.attack], ['flinch', fig.flinch]])) {
      for (const [endLabel, frame] of /** @type {const} */ ([
        ['first', clip.frames[0]],
        ['last', clip.frames[clip.frames.length - 1]],
      ])) {
        if (!frame) continue;
        for (let b = 0; b < frame.rotations.length; b++) {
          if (!frame.present[b]) continue;
          const deg = quatAngleDeg(ID, frame.rotations[b] ?? ID);
          if (deg > maxEndDeg) {
            maxEndDeg = deg;
            if (deg > LIMIT.endIdentityDeg) worstEndWhere = `${name} ${endLabel} ${fig.bones[b] ?? b} (${deg.toFixed(4)} deg)`;
          }
        }
        const dropAbs = Math.abs(frame.dropMetres);
        if (dropAbs > maxEndDrop) {
          maxEndDrop = dropAbs;
          if (dropAbs > TOL) worstEndWhere = `${name} ${endLabel} drop ${mm(frame.dropMetres).toFixed(2)} mm`;
        }
        const weightErr = Math.abs(frame.walkBlendWeight - 1);
        if (weightErr > maxWeightErr) {
          maxWeightErr = weightErr;
          if (weightErr > TOL) worstEndWhere = `${name} ${endLabel} walk weight ${frame.walkBlendWeight.toFixed(4)}`;
        }
      }
    }
    const endOk = maxEndDeg <= LIMIT.endIdentityDeg && maxEndDrop <= TOL && maxWeightErr <= TOL;
    record(
      'overlay end identity',
      `${maxEndDeg.toExponential(1)} deg, ${mm(maxEndDrop).toFixed(2)} mm`,
      `<= ${LIMIT.endIdentityDeg.toExponential(0)} deg, 0.01 mm, w=1`,
      endOk ? 'exact' : worstEndWhere,
      endOk,
      `overlay boundary not identity: ${worstEndWhere}`,
    );

    const hitAt = fig.extras.hitAtSimSeconds;
    const keySpan = fig.attack.duration / (fig.attack.keys - 1);
    let earliestPeak = Infinity;
    let latestPeak = -Infinity;
    let standMin = Infinity;
    let standMax = -Infinity;
    for (const speed of [0, 0.9, 3.0]) {
      const phases = 12;
      for (let pi = 0; pi < phases; pi++) {
        const p = pi / phases;
        const knots =
          speed > 0
            ? strikeKnots(fig.attack.duration, fig.attack.keys, fig.attack.dt, fig.walk.keys, p, speed / fig.extras.strideMetres)
            : strikeKnots(fig.attack.duration, fig.attack.keys, fig.attack.dt, fig.idle.keys, p, 1 / fig.idle.span);
        const peak = analyzeCurve(
          (t) => {
            const pose = fig.compose({
              speed,
              cursor: speed > 0 ? p + (speed * t) / fig.extras.strideMetres : 0,
              idleTime: speed === 0 ? p * fig.idle.span + t : 0,
              attack: t,
            });
            let maxZ = -Infinity;
            for (const pt of posedUnique(pose, spec.hitHand)) if (pt[2] > maxZ) maxZ = pt[2];
            return maxZ;
          },
          knots,
          4,
        ).maxIn(0, fig.attack.duration);
        if (speed === 0) {
          if (peak.x < standMin) standMin = peak.x;
          if (peak.x > standMax) standMax = peak.x;
        }
        if (peak.x < earliestPeak) earliestPeak = peak.x;
        if (peak.x > latestPeak) latestPeak = peak.x;
      }
    }
    const earlyOk = earliestPeak >= hitAt - 1e-9;
    const lateErrKeys = (latestPeak - hitAt) / keySpan;
    const lateOk = latestPeak <= hitAt + keySpan * LIMIT.hitLateKeys + 1e-9;
    const lateMarginMs = (hitAt + keySpan * LIMIT.hitLateKeys - latestPeak) * 1000;
    const earlyMarginMs = (earliestPeak - hitAt) * 1000;
    record(
      'strike hit timing',
      `${earliestPeak.toFixed(3)}..${latestPeak.toFixed(3)} s (stand ${standMin.toFixed(3)}..${standMax.toFixed(3)} s)`,
      `${hitAt.toFixed(2)}..${(hitAt + keySpan).toFixed(3)} s`,
      `early ${earlyMarginMs >= 0 ? '+' : ''}${earlyMarginMs.toFixed(1)} ms / late ${lateMarginMs >= 0 ? '+' : ''}${lateMarginMs.toFixed(1)} ms`,
      earlyOk && lateOk,
      !earlyOk
        ? `strike hits early at ${earliestPeak.toFixed(4)} s before windup ${hitAt.toFixed(3)} s`
        : `strike hits late at ${latestPeak.toFixed(4)} s (${lateErrKeys.toFixed(2)} keys past ${hitAt.toFixed(3)} s, limit ${LIMIT.hitLateKeys} key)`,
    );

    const handCenter = (/** @type {{ x: Xform[] }} */ pose) => {
      const pts = posedUnique(pose, spec.hitHand);
      /** @type {[number, number, number]} */
      const sum = [0, 0, 0];
      for (const pt of pts) {
        sum[0] += pt[0];
        sum[1] += pt[1];
        sum[2] += pt[2];
      }
      return /** @type {Vec3} */ ([sum[0] / pts.length, sum[1] / pts.length, sum[2] / pts.length]);
    };
    const restartAt = spec.attackRestartSeconds;
    let worstRestart = 0;
    for (const speed of [0, 0.9, 3.0]) {
      for (let pi = 0; pi < 16; pi++) {
        const p = pi / 16;
        const base = speed > 0 ? { speed, cursor: p } : { speed: 0, idleTime: p * fig.idle.span };
        const atEnd = fig.compose({ ...base, attack: restartAt });
        const atStart = fig.compose({ ...base, attack: 0 });
        const d = len(sub(handCenter(atStart), handCenter(atEnd)));
        if (d > worstRestart) worstRestart = d;
      }
    }
    const restartMm = mm(worstRestart);
    const restartMargin = LIMIT.restartJumpMm - restartMm;
    record(
      'strike restart jump',
      `${restartMm.toFixed(2)} mm`,
      `<= ${LIMIT.restartJumpMm.toFixed(1)} mm`,
      `${restartMargin >= 0 ? '+' : ''}${restartMargin.toFixed(2)} mm`,
      restartMm <= LIMIT.restartJumpMm,
      `strike restart at ${restartAt.toFixed(2)} -> 0.00 s jumps hand by ${restartMm.toFixed(2)} mm (limit ${LIMIT.restartJumpMm} mm)`,
      restartMargin,
    );

    let maxQuatStep = 0;
    let stepWhere = '';
    for (const [name, clip] of /** @type {const} */ ([['attack', fig.attack], ['flinch', fig.flinch]])) {
      for (let k = 1; k < clip.frames.length; k++) {
        const prev = clip.frames[k - 1];
        const cur = clip.frames[k];
        if (!prev || !cur) continue;
        for (let b = 0; b < fig.bones.length; b++) {
          if (!cur.present[b]) continue;
          const deg = quatAngleDeg(prev.rotations[b] ?? ID, cur.rotations[b] ?? ID);
          if (deg > maxQuatStep) {
            maxQuatStep = deg;
            stepWhere = `${name} key ${k} ${fig.bones[b] ?? b}`;
          }
        }
      }
    }
    const stepMargin = LIMIT.quatStepDeg - maxQuatStep;
    record(
      'overlay max quat step',
      `${maxQuatStep.toFixed(1)} deg (${stepWhere})`,
      `< ${LIMIT.quatStepDeg.toFixed(0)} deg`,
      `${stepMargin >= 0 ? '+' : ''}${stepMargin.toFixed(1)} deg`,
      maxQuatStep < LIMIT.quatStepDeg,
      `overlay rotation jumps ${maxQuatStep.toFixed(1)} deg at ${stepWhere} (limit < ${LIMIT.quatStepDeg} deg)`,
    );
  }

  // 7. Exact 15-axis SAT OBB hand-in-body check across stand, walk 0.9, walk 3.0, walk+flinch.
  {
    const dur = fig.attack.duration;
    let worstObb = 0;
    let worstObbWhere = 'none';
    for (const [label, speed, withFlinch] of /** @type {const} */ ([
      ['stand', 0, false],
      ['walk 0.9', 0.9, false],
      ['walk 3.0', 3.0, false],
      ['walk+flinch', 0.9, true],
    ])) {
      for (let pi = 0; pi < 16; pi++) {
        const p = pi / 16;
        for (let i = 0; i <= 45; i++) {
          const t = (i / 45) * dur;
          const pose = fig.compose({
            speed,
            cursor: speed > 0 ? p + (speed * t) / fig.extras.strideMetres : 0,
            idleTime: speed === 0 ? p * fig.idle.span + t : 0,
            attack: t,
            flinch: withFlinch ? 0.12 : null,
          });
          for (const h of spec.handBones) {
            const hIdx = fig.boneIndex.get(h);
            const hBox = spec.tBoxes[h];
            const hRest = spec.restBoxXform[h];
            if (hIdx === undefined || !hBox || !hRest) continue;
            const hXf = pose.x[hIdx];
            if (!hXf) continue;
            const xH = composeXform(hXf, hRest);
            for (const bodyBone of spec.bodyBones) {
              const bIdx = fig.boneIndex.get(bodyBone);
              const bBox = spec.tBoxes[bodyBone];
              const bRest = spec.restBoxXform[bodyBone];
              if (bIdx === undefined || !bBox || !bRest) continue;
              const bXf = pose.x[bIdx];
              if (!bXf) continue;
              const d = obbPenetration(hBox, xH, bBox, composeXform(bXf, bRest));
              if (d > worstObb) {
                worstObb = d;
                worstObbWhere = `${label} ${h} in ${bodyBone} @ ${t.toFixed(2)} s`;
              }
            }
          }
        }
      }
    }
    const obbMm = mm(worstObb);
    const obbMargin = LIMIT.handObbMm - obbMm;
    record(
      'hand-in-body OBB',
      `${obbMm.toFixed(2)} mm (${worstObbWhere})`,
      `<= ${LIMIT.handObbMm.toFixed(1)} mm`,
      `${obbMargin >= 0 ? '+' : ''}${obbMargin.toFixed(2)} mm`,
      obbMm <= LIMIT.handObbMm,
      `hand penetrates body by ${obbMm.toFixed(2)} mm (${worstObbWhere}, limit ${LIMIT.handObbMm} mm)`,
      obbMargin,
    );
  }

  // 8. Lower-body spine unwind: Rule 4 ramp (|a| up to yawLimit, yawLimit up to 180-yawLimit, 180-|a| back to 0 at +-180),
  //    identical +-180 poses, and ground height invariant under actor-origin rotation.
  if (fig.lowerBody !== null) {
    const yawLimDeg = fig.lowerBody.yawLimitRad * DEG;
    const base = fig.compose({ speed: 0.9, cursor: 0.25, attack: 0.3 });
    const upperBones = [fig.extras.headBone, spec.hitHand];
    const footMinY = (/** @type {{ x: Xform[] }} */ p) => {
      let lo = Infinity;
      for (const name of fig.extras.groundBones) {
        for (const v of posedUnique(p, name)) if (v[1] < lo) lo = v[1];
      }
      return lo;
    };
    const baseMinY = footMinY(base);
    let maxAimErrDeg = 0;
    let maxYDriftMm = 0;
    for (const deg of [-180, -179, -150, -120, -90, -yawLimDeg, -45, 45, yawLimDeg, 90, 120, 150, 179, 180]) {
      const turned = fig.compose({ speed: 0.9, cursor: 0.25, attack: 0.3, lowerBodyTurn: deg * RAD });
      const aDeg = ((((deg + 180) % 360) + 360) % 360) - 180;
      const mag = Math.abs(aDeg);
      const uMag = Math.min(mag, yawLimDeg, Math.max(0, 180 - mag));
      const unwindDeg = aDeg < 0 ? -uMag : uMag;
      const leftover = deg - unwindDeg;
      const s = Math.sin(leftover * RAD);
      const c = Math.cos(leftover * RAD);
      /** @type {Mat3} */
      const wantTurn = [c, 0, s, 0, 1, 0, -s, 0, c];
      for (const name of upperBones) {
        const b = fig.boneIndex.get(name);
        if (b === undefined) continue;
        const baseXf = base.x[b];
        const turnedXf = turned.x[b];
        if (!baseXf || !turnedXf) continue;
        const err = quatAngleDeg(matToQuat(turnedXf.r), matToQuat(mulMM(wantTurn, baseXf.r)));
        if (err > maxAimErrDeg) maxAimErrDeg = err;
      }
      const yDrift = mm(Math.abs(footMinY(turned) - baseMinY));
      if (yDrift > maxYDriftMm) maxYDriftMm = yDrift;
    }
    const p180 = fig.compose({ speed: 0.9, cursor: 0.25, attack: 0.3, lowerBodyTurn: 180 * RAD });
    const m180 = fig.compose({ speed: 0.9, cursor: 0.25, attack: 0.3, lowerBodyTurn: -180 * RAD });
    for (const name of upperBones) {
      const b = fig.boneIndex.get(name);
      if (b === undefined) continue;
      const a = p180.x[b];
      const d = m180.x[b];
      if (!a || !d) continue;
      const seamErr = quatAngleDeg(matToQuat(a.r), matToQuat(d.r));
      if (seamErr > maxAimErrDeg) maxAimErrDeg = seamErr;
    }
    const ok = maxAimErrDeg < 1e-6 && maxYDriftMm < 1e-6;
    record(
      'lower-body spine unwind',
      `${maxAimErrDeg.toExponential(1)} deg, ${maxYDriftMm.toExponential(1)} mm Y`,
      '< 1e-6 deg & mm',
      ok ? `limit ${yawLimDeg.toFixed(0)} deg` : 'DRIFT',
      ok,
      `lower-body unwind drifted ${maxAimErrDeg.toExponential(2)} deg / ${maxYDriftMm.toExponential(2)} mm Y`,
    );
  }

  return { ok: failures.length === 0, rows, failures, worstDistanceMarginMm };
}

/**
 * Formats every margin row as one aligned table.
 * @param {readonly MarginRow[]} rows
 * @returns {string}
 */
export function formatMarginTable(rows) {
  const headers = ['check', 'measured', 'limit', 'margin', 'status'];
  const cells = rows.map((r) => [r.name, r.measured, r.limit, r.margin, r.ok ? 'PASS' : 'FAIL']);
  const widths = headers.map((h, i) => Math.max(h.length, ...cells.map((c) => (c[i] ?? '').length)));
  const fmt = (/** @type {readonly string[]} */ row) =>
    row.map((cell, i) => cell.padEnd(widths[i] ?? 0)).join('  ');
  const rule = widths.map((w) => '-'.repeat(w)).join('  ');
  return [fmt(headers), rule, ...cells.map(fmt)].join('\n');
}

/** @param {Uint8Array} bytes */
function sha256Hex(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

/**
 * Computes the canonical pack digest over sorted `path\0size\0sha256\n` lines.
 * @param {Record<string, { bytes: number, sha256: string }>} files
 */
export function packDigest(files) {
  const hash = createHash('sha256');
  for (const rel of Object.keys(files).sort()) {
    const entry = files[rel];
    if (!entry) continue;
    hash.update(`${rel}\0${entry.bytes}\0${entry.sha256}\n`, 'utf8');
  }
  return hash.digest('hex');
}

/**
 * @param {string} targetPath
 * @param {Uint8Array | string} content
 */
function writeAtomic(targetPath, content) {
  mkdirSync(dirname(targetPath), { recursive: true });
  const tmp = `${targetPath}.tmp.${process.pid}`;
  writeFileSync(tmp, content);
  renameSync(tmp, targetPath);
}

/**
 * @param {string[]} argv
 */
function parseArgs(argv) {
  let ual1 = '';
  let ual2 = '';
  let out = '';
  let pin = '';
  let writePin = false;
  let margins = false;
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--ual1') ual1 = argv[++i] ?? '';
    else if (arg === '--ual2') ual2 = argv[++i] ?? '';
    else if (arg === '--out') out = argv[++i] ?? '';
    else if (arg === '--pin') pin = argv[++i] ?? '';
    else if (arg === '--write-pin') writePin = true;
    else if (arg === '--margins') margins = true;
    else throw new Error(`unknown argument: ${arg}`);
  }
  if (!ual1 || !ual2 || !out) {
    throw new Error('usage: bake.mjs --ual1 <path> --ual2 <path> --out <dir> [--pin <path>] [--write-pin] [--margins]');
  }
  if (writePin && !pin) throw new Error('--write-pin requires --pin <path>');
  return { ual1, ual2, out, pin, writePin, margins };
}

async function main() {
  const { checkCurveHelper } = await import('./curve-check.mjs');
  checkCurveHelper(analyzeCurve);
  const args = parseArgs(process.argv.slice(2));
  const ual1Bytes = new Uint8Array(readFileSync(args.ual1));
  const ual2Bytes = new Uint8Array(readFileSync(args.ual2));
  const built = buildZombie1({ ual1: ual1Bytes, ual2: ual2Bytes });
  const report = checkBakedFigure(built.glb, built.checkSpec);

  if (!report.ok) {
    console.error(formatMarginTable(report.rows));
    for (const msg of report.failures) console.error(`bake: FAIL: ${msg}`);
    process.exit(1);
  }

  const manifestObj = {
    dolls: [],
    models: [
      {
        id: built.id,
        kind: 'figure',
        pack: built.pack,
        path: built.relPath,
      },
    ],
    motions: [],
  };
  const manifestBytes = new Uint8Array(Buffer.from(`${canonicalJson(manifestObj)}\n`, 'utf8'));

  /** @type {Record<string, { bytes: number, sha256: string }>} */
  const files = {
    [built.relPath]: { bytes: built.glb.byteLength, sha256: sha256Hex(built.glb) },
    'manifest.json': { bytes: manifestBytes.byteLength, sha256: sha256Hex(manifestBytes) },
  };
  const sortedFiles = /** @type {Record<string, { bytes: number, sha256: string }>} */ ({});
  for (const key of Object.keys(files).sort()) {
    const entry = files[key];
    if (entry) sortedFiles[key] = entry;
  }
  const digest = packDigest(sortedFiles);
  const pinObject = {
    packs: {
      [built.pack]: {
        files: sortedFiles,
        sha256: digest,
      },
    },
  };
  const pinText = `${JSON.stringify(pinObject, null, 2)}\n`;

  if (args.writePin) {
    writeAtomic(args.pin, pinText);
  } else if (args.pin) {
    const expected = /** @type {typeof pinObject} */ (JSON.parse(readFileSync(args.pin, 'utf8')));
    const expectedPack = expected.packs?.[built.pack];
    if (!expectedPack) throw new Error(`${args.pin} lacks pack ${built.pack}`);
    for (const [rel, got] of Object.entries(sortedFiles)) {
      const want = expectedPack.files?.[rel];
      if (!want || want.bytes !== got.bytes || want.sha256 !== got.sha256) {
        throw new Error(
          `baked ${built.pack}/${rel} (${got.bytes} B, ${got.sha256}) differs from ${args.pin} (${want?.bytes ?? 'missing'} B, ${want?.sha256 ?? 'missing'}); run scripts/figures.sh --write-pin if intentional`,
        );
      }
    }
    if (expectedPack.sha256 !== digest) {
      throw new Error(
        `baked pack ${built.pack} sha256 ${digest} differs from ${args.pin} ${expectedPack.sha256}`,
      );
    }
  }

  // Stage into a fresh sibling directory and move into place so no stale files survive.
  const outRoot = resolve(args.out);
  const packDir = join(outRoot, built.pack);
  const stageDir = `${packDir}.staging.${process.pid}`;
  mkdirSync(outRoot, { recursive: true });
  rmSync(stageDir, { recursive: true, force: true });
  mkdirSync(dirname(join(stageDir, built.relPath)), { recursive: true });
  writeFileSync(join(stageDir, 'manifest.json'), manifestBytes);
  writeFileSync(join(stageDir, built.relPath), built.glb);
  rmSync(packDir, { recursive: true, force: true });
  renameSync(stageDir, packDir);

  if (args.margins) {
    console.log(formatMarginTable(report.rows));
  }
  const glbEntry = sortedFiles[built.relPath];
  console.log(
    `figures: baked ${built.pack}/${built.id} (${glbEntry?.bytes ?? 0} B, glb ${(glbEntry?.sha256 ?? '').slice(0, 12)}, pack ${digest.slice(0, 12)}, min margin +${report.worstDistanceMarginMm.toFixed(2)} mm)`,
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  await main();
}
