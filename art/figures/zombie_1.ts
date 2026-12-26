// mork's own zombie figure: plain boxes on 22 UAL joints, driven by Quaternius' Universal Animation
// Library (UAL1 + UAL2, CC0). All UAL bone names live here and nowhere outside art/.

import { readGlb, writeFigureGlb } from '../lib/glb.ts';
import type { FigureExtrasMork, FigureGlbInput } from '../lib/glb.ts';
import { liftAnkle, trapezoidRamp } from '../lib/ik.ts';
import type { LegChain } from '../lib/ik.ts';
import { add, ax, mulMV, qinv, qmul, qnorm, qrot, quatToMat, slerp, sub, ID } from '../lib/math.ts';
import type { Quat, Vec3, Vec4, Xform } from '../lib/math.ts';
import { box, boxCorners, buildRigidBoxesMesh, limbBox } from '../lib/shapes.ts';
import type { Box } from '../lib/shapes.ts';
import {
  computeOverlayDeltas,
  nodeIndexByName,
  overlayDeltasToLocal,
  restLocalTransforms,
  sampleClipKeys,
  sampleOverlayDeltas,
  worldPoses,
} from '../lib/ual.ts';
import type { SampledPose } from '../lib/ual.ts';

const PARENT_OF: Readonly<Record<string, string | null>> = {
  pelvis: null,
  spine_01: 'pelvis',
  spine_02: 'spine_01',
  spine_03: 'spine_02',
  neck_01: 'spine_03',
  Head: 'neck_01',
  clavicle_l: 'spine_03',
  upperarm_l: 'clavicle_l',
  lowerarm_l: 'upperarm_l',
  hand_l: 'lowerarm_l',
  thigh_l: 'pelvis',
  calf_l: 'thigh_l',
  foot_l: 'calf_l',
  ball_l: 'foot_l',
  clavicle_r: 'spine_03',
  upperarm_r: 'clavicle_r',
  lowerarm_r: 'upperarm_r',
  hand_r: 'lowerarm_r',
  thigh_r: 'pelvis',
  calf_r: 'thigh_r',
  foot_r: 'calf_r',
  ball_r: 'foot_r',
};

const BONES = Object.keys(PARENT_OF);
const PARENTS = BONES.map((b) => {
  const p = PARENT_OF[b];
  return p === null || p === undefined ? -1 : BONES.indexOf(p);
});
const ROOT_BONE = 'pelvis';
const UPPER_BONES = BONES.filter(
  (b) => b !== 'pelvis' && !b.startsWith('thigh_') && !b.startsWith('calf_') && !b.startsWith('foot_') && !b.startsWith('ball_'),
);
const ARM_BONES = BONES.filter(
  (b) => b.startsWith('clavicle_') || b.startsWith('upperarm_') || b.startsWith('lowerarm_') || b.startsWith('hand_'),
);
const GROUND_BONES = ['foot_l', 'ball_l', 'foot_r', 'ball_r'] as const;
const BODY_BONES = ['thigh_l', 'thigh_r', 'pelvis', 'spine_01', 'spine_02', 'spine_03'] as const;
const HAND_BONES = ['hand_l', 'hand_r'] as const;

const LEG_L: LegChain = { thigh: 'thigh_l', calf: 'calf_l', foot: 'foot_l', ball: 'ball_l' };
const LEG_R: LegChain = { thigh: 'thigh_r', calf: 'calf_r', foot: 'foot_r', ball: 'ball_r' };

const SOURCE_HZ = 30;
const LOOP_KEYS = 40;
const LOOP_SPAN = LOOP_KEYS / SOURCE_HZ;
const STRIDE_METRES = 1.34;
const IDLE_BLEND_SPEED = 0.3;
const ATTACK_KEYS = 46;
const ATTACK_SECONDS = 1.0;
// Game bash cadence (`content/packs/mork.bestiary.ts`, `zombie_1.bash.interval_s`), independent of the clip length.
const BASH_INTERVAL_SECONDS = 1.0;
const HIT_AT_SECONDS = 0.4;
const ATTACK_RELEASE_SECONDS = 0.125;
const FLINCH_SECONDS = 1 / 3;
const ARM_HOLDOUT_DEG = 20;

export interface LegCheckSpec {
  readonly label: string;
  readonly thigh: string;
  readonly calf: string;
  readonly foot: string;
  readonly ball: string;
  readonly planted: readonly [number, number];
  readonly hingeRest: Vec3;
  readonly ballRefRest: Vec3;
}

export interface FigureCheckSpec {
  readonly restWorldPos: Readonly<Record<string, Vec3>>;
  readonly restWorldRot: Readonly<Record<string, Quat>>;
  readonly restBoxXform: Readonly<Record<string, Xform>>;
  readonly tBoxes: Readonly<Record<string, Box>>;
  readonly expectedRestCorners: Readonly<Record<string, readonly Vec3[]>>;
  readonly uncorrectedWalk: readonly SampledPose[];
  readonly legs: readonly LegCheckSpec[];
  readonly hitHand: string;
  readonly handBones: readonly string[];
  readonly bodyBones: readonly string[];
  readonly attackRestartSeconds: number;
}

export interface BuiltFigure {
  readonly pack: string;
  readonly id: string;
  readonly relPath: string;
  readonly glbInput: FigureGlbInput;
  readonly glb: Uint8Array;
  readonly checkSpec: FigureCheckSpec;
}

function armHoldoutDeg(k: number): number {
  if (k < 36) return 0;
  if (k < 46) {
    const s = Math.sin((Math.PI * (k - 36)) / 20);
    return ARM_HOLDOUT_DEG * s * s;
  }
  if (k <= 50) return ARM_HOLDOUT_DEG;
  const c = Math.cos((Math.PI * (k - 50)) / 8);
  return ARM_HOLDOUT_DEG * c * c;
}

function colorOf(bone: string, normal: Vec3): Vec4 {
  if (bone === 'Head' && normal[2] === 1) return [0.55, 0.42, 0.05, 1];
  if (bone.endsWith('_l')) {
    return bone.startsWith('foot_') || bone.startsWith('ball_') || bone.startsWith('hand_')
      ? [0.02, 0.07, 0.25, 1]
      : [0.05, 0.18, 0.55, 1];
  }
  if (bone.endsWith('_r')) {
    return bone.startsWith('foot_') || bone.startsWith('ball_') || bone.startsWith('hand_')
      ? [0.25, 0.03, 0.02, 1]
      : [0.55, 0.08, 0.05, 1];
  }
  return bone === 'Head' || bone === 'spine_02' || bone === 'pelvis'
    ? [0.12, 0.2, 0.1, 1]
    : [0.2, 0.32, 0.16, 1];
}

export function buildZombie1(sources: { readonly ual1: Uint8Array; readonly ual2: Uint8Array }): BuiltFigure {
  const u1 = readGlb(sources.ual1);
  const u2 = readGlb(sources.ual2);
  const i1 = nodeIndexByName(u1);
  const i2 = nodeIndexByName(u2);

  const tWorldAll = worldPoses(u2);
  const tPos: Record<string, Vec3> = {};
  const tRot: Record<string, Quat> = {};
  for (const b of BONES) {
    const idx = i2.get(b);
    if (idx === undefined) throw new Error(`UAL2 lacks bone ${b}`);
    tPos[b] = tWorldAll[idx]!.t;
    tRot[b] = tWorldAll[idx]!.r;
  }
  const tAt = (name: string): Vec3 => {
    const idx = i2.get(name);
    if (idx === undefined) throw new Error(`UAL2 lacks node ${name}`);
    return tWorldAll[idx]!.t;
  };

  const idleKeys = sampleClipKeys(u2, i2, 'Zombie_Idle_Loop', BONES, SOURCE_HZ);
  const walkRaw = sampleClipKeys(u2, i2, 'Zombie_Walk_Fwd_Loop', BONES, SOURCE_HZ);
  const scratchKeys = sampleClipKeys(u2, i2, 'Zombie_Scratch', BONES, SOURCE_HZ);
  const flinchKeys = sampleClipKeys(u1, i1, 'Hit_Chest', BONES, SOURCE_HZ);

  if (idleKeys.length !== LOOP_KEYS + 1) throw new Error(`Zombie_Idle_Loop has ${idleKeys.length} keys`);
  if (walkRaw.length !== LOOP_KEYS + 1) throw new Error(`Zombie_Walk_Fwd_Loop has ${walkRaw.length} keys`);

  const rest = idleKeys[0]!;
  const toRest = (b: string, p: Vec3): Vec3 =>
    add(rest.p[b]!, qrot(qmul(rest.w[b]!, qinv(tRot[b]!)), sub(p, tPos[b]!)));
  const hingeOf = (thigh: string): Vec3 => qrot(qmul(rest.w[thigh]!, qinv(tRot[thigh]!)), [1, 0, 0]);
  const hingeL = hingeOf(LEG_L.thigh);
  const hingeR = hingeOf(LEG_R.thigh);

  // Swing-only leg lifts leaving planted stances (L 0..20, R 20..40) untouched.
  const walkFixed = walkRaw.slice(0, LOOP_KEYS).map((frame, k) => {
    const liftedL = liftAnkle(
      frame,
      LEG_L,
      PARENT_OF,
      rest.w,
      hingeL,
      trapezoidRamp(k, 20, 23, 28, 31, 0.05),
      k,
    );
    return liftAnkle(
      liftedL,
      LEG_R,
      PARENT_OF,
      rest.w,
      hingeR,
      trapezoidRamp(k, 0, 3, 17, 20, 0.034),
      k,
    );
  });

  // Plain box shapes positioned in T-pose and carried rigidly into rest (idle[0]).
  const yOf = (name: string): number => tAt(name)[1];
  const boxes: Record<string, Box> = {
    pelvis: box([-0.15, yOf('pelvis') - 0.07, -0.1], [0.15, yOf('spine_01'), 0.09]),
    spine_01: box([-0.12, yOf('spine_01'), -0.09], [0.12, yOf('spine_02'), 0.08]),
    spine_02: box([-0.15, yOf('spine_02'), -0.11], [0.15, yOf('spine_03'), 0.1]),
    spine_03: box([-0.19, yOf('spine_03'), -0.13], [0.19, yOf('neck_01'), 0.1]),
    neck_01: box([-0.05, yOf('neck_01'), -0.07], [0.05, yOf('Head'), 0.03]),
    Head: box([-0.09, yOf('Head'), -0.1], [0.09, 1.88, 0.1]),
  };
  for (const side of ['l', 'r'] as const) {
    const sign = side === 'l' ? 1 : -1;
    const xLo = sign > 0 ? 0.05 : -0.14;
    const xHi = sign > 0 ? 0.14 : -0.05;
    boxes[`clavicle_${side}`] = limbBox(tAt(`clavicle_${side}`), tAt(`upperarm_${side}`), [0.035, 0.035, 0.035]);
    boxes[`upperarm_${side}`] = limbBox(tAt(`upperarm_${side}`), tAt(`lowerarm_${side}`), [0.055, 0.055, 0.055]);
    boxes[`lowerarm_${side}`] = limbBox(tAt(`lowerarm_${side}`), tAt(`hand_${side}`), [0.042, 0.042, 0.042]);
    boxes[`hand_${side}`] = limbBox(tAt(`hand_${side}`), tAt(`middle_03_${side}`), [0.02, 0.022, 0.05]);
    boxes[`thigh_${side}`] = limbBox(tAt(`thigh_${side}`), tAt(`calf_${side}`), [0.075, 0.075, 0.075]);
    boxes[`calf_${side}`] = limbBox(tAt(`calf_${side}`), tAt(`foot_${side}`), [0.055, 0.055, 0.055]);
    boxes[`foot_${side}`] = box([xLo, 0, -0.1], [xHi, 0.1, 0.1]);
    boxes[`ball_${side}`] = box([xLo, 0, 0.1], [xHi, 0.06, 0.2]);
  }

  const mesh = buildRigidBoxesMesh(BONES, boxes, rest.p, rest.w, tPos, tRot, colorOf);
  const restLocal = restLocalTransforms(BONES, PARENTS, rest);

  // Looping idle and walk clips: N distinct keys (dropping the duplicated terminal key).
  const loopTimes = Array.from({ length: LOOP_KEYS }, (_, k) => k / SOURCE_HZ);
  const loopRotations = (frames: readonly SampledPose[]): Map<number, Quat[]> => {
    const map = new Map<number, Quat[]>();
    for (let b = 0; b < BONES.length; b++) {
      const name = BONES[b]!;
      const p = PARENTS[b]!;
      map.set(
        b,
        frames.map((f) => (p < 0 ? qnorm(f.w[name]!) : qnorm(f.q[name]!))),
      );
    }
    return map;
  };
  const idleFrames = idleKeys.slice(0, LOOP_KEYS);
  const idleRootTranslations = idleFrames.map((f) => f.p[ROOT_BONE]!);
  const walkRootTranslations = walkFixed.map((f) => f.p[ROOT_BONE]!);

  // Strike overlay: hold upperarm_r out 20 deg across keys 36..54, keep keys 0..18 exact (hit at 0.40 s),
  // warp keys 18..54 into 18..45 (1.0 s total), and fade boundary keys to rest identity.
  const rawStrike = computeOverlayDeltas(scratchKeys, rest, rest, UPPER_BONES, ROOT_BONE, 'spine_01', () => 1).map(
    (d, k) => ({
      ...d,
      upperarm_r: qnorm(qmul(ax(2, -armHoldoutDeg(k)), d.upperarm_r!)),
    }),
  );
  const strikeDeltas: Record<string, Quat>[] = [];
  for (let k = 0; k < ATTACK_KEYS; k++) {
    let base: Record<string, Quat>;
    if (k <= 18) {
      base = rawStrike[k]!;
    } else {
      const s = (k - 18) / 27;
      const u = 18 + 27 * s + 9 * (3 * s * s - 2 * s * s * s);
      base = sampleOverlayDeltas(rawStrike, UPPER_BONES, u);
    }
    const f = k < 3 ? k / 3 : k > 41 ? (45 - k) / 4 : 1;
    const faded: Record<string, Quat> = {};
    for (const b of UPPER_BONES) faded[b] = qnorm(slerp(ID, base[b]!, f));
    strikeDeltas.push(faded);
  }
  const strikeTimes = Array.from({ length: ATTACK_KEYS }, (_, k) => (k * ATTACK_SECONDS) / (ATTACK_KEYS - 1));
  const strikeRotations = overlayDeltasToLocal(strikeDeltas, BONES, PARENTS, rest, UPPER_BONES);

  // Flinch overlay: relative to Hit_Chest[0], faded to identity over its last third.
  const flinchDeltas = computeOverlayDeltas(
    flinchKeys,
    flinchKeys[0]!,
    rest,
    UPPER_BONES,
    ROOT_BONE,
    'spine_01',
    (k) => Math.min(1, (flinchKeys.length - 1 - k) / 3.4),
  );
  const flinchTimes = Array.from({ length: flinchKeys.length }, (_, k) => (k * FLINCH_SECONDS) / (flinchKeys.length - 1));
  const flinchRotations = overlayDeltasToLocal(flinchDeltas, BONES, PARENTS, rest, UPPER_BONES);

  const extras: FigureExtrasMork = {
    headBone: 'Head',
    lookAt: { yawLimitDeg: 35, turnRateDegPerSecond: 120 },
    groundBones: [...GROUND_BONES],
    strideMetres: STRIDE_METRES,
    idleBlendSpeed: IDLE_BLEND_SPEED,
    hitAtSimSeconds: HIT_AT_SECONDS,
    attackReleaseSeconds: ATTACK_RELEASE_SECONDS,
    attackFreedBones: [...ARM_BONES],
    flinchReleaseSeconds: 0,
    flinchFreedBones: [],
    lowerBody: {
      yawLimitDeg: 60,
      spine: [
        { bone: 'spine_01', share: 1 / 3 },
        { bone: 'spine_02', share: 1 / 3 },
        { bone: 'spine_03', share: 1 / 3 },
      ],
    },
    clips: {
      idle: { spanSeconds: LOOP_SPAN },
      walk: { spanSeconds: LOOP_SPAN, cycles: 1 },
    },
  };

  const glbInput: FigureGlbInput = {
    name: 'zombie_1',
    bones: BONES,
    parents: PARENTS,
    restLocalTranslation: restLocal.translations,
    restLocalRotation: restLocal.rotations,
    restWorldRotation: BONES.map((b) => rest.w[b]!),
    restWorldPosition: BONES.map((b) => rest.p[b]!),
    positions: mesh.positions,
    normals: mesh.normals,
    colors: mesh.colors,
    joints: mesh.joints,
    indices: mesh.indices,
    clips: [
      {
        name: 'idle',
        times: loopTimes,
        rootTranslations: idleRootTranslations,
        boneRotations: loopRotations(idleFrames),
      },
      {
        name: 'walk',
        times: loopTimes,
        rootTranslations: walkRootTranslations,
        boneRotations: loopRotations(walkFixed),
      },
      {
        name: 'attack',
        times: strikeTimes,
        boneRotations: strikeRotations,
      },
      {
        name: 'flinch',
        times: flinchTimes,
        boneRotations: flinchRotations,
      },
    ],
    extras,
  };

  const glb = writeFigureGlb(glbInput);

  const restBoxXform: Record<string, Xform> = {};
  const expectedRestCorners: Record<string, Vec3[]> = {};
  for (const b of BONES) {
    const r = quatToMat(qmul(rest.w[b]!, qinv(tRot[b]!)));
    restBoxXform[b] = { r, t: sub(rest.p[b]!, mulMV(r, tPos[b]!)) };
    expectedRestCorners[b] = boxCorners(boxes[b]!).map((c) => toRest(b, c));
  }

  const makeLegSpec = (label: string, leg: LegChain, planted: readonly [number, number], hingeRest: Vec3, sideX: number): LegCheckSpec => ({
    label,
    thigh: leg.thigh,
    calf: leg.calf,
    foot: leg.foot,
    ball: leg.ball,
    planted,
    hingeRest,
    ballRefRest: toRest(leg.foot, [sideX, 0, 0.1]),
  });

  const checkSpec: FigureCheckSpec = {
    restWorldPos: rest.p,
    restWorldRot: rest.w,
    restBoxXform,
    tBoxes: boxes,
    expectedRestCorners,
    uncorrectedWalk: walkRaw.slice(0, LOOP_KEYS),
    legs: [
      makeLegSpec('L', LEG_L, [0, 20], hingeL, 0.095),
      makeLegSpec('R', LEG_R, [20, 40], hingeR, -0.095),
    ],
    hitHand: 'hand_r',
    handBones: [...HAND_BONES],
    bodyBones: [...BODY_BONES],
    attackRestartSeconds: BASH_INTERVAL_SECONDS,
  };

  return {
    pack: 'mork.figures',
    id: 'zombie_1',
    relPath: 'assets/models/actors/zombie_1.glb',
    glbInput,
    glb,
    checkSpec,
  };
}
