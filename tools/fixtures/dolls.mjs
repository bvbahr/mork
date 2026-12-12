// The doll cases (slice/avatar, task doll-load): each doll a kind is drawn as, posed by skelly-assets' own doll
// kinematics (site/kinematics.mjs, boneTransforms) from the release's rig and motions files, the files the core loads.
// They hold what does not hang on which clip plays a role: the rig at rest, every stance's base with its oscillators
// over it, the eye, at rest and standing in each stance's base, and every bone's joint, read, built and held in its own
// order (a forearm twists last, `pronates`). A clip a role plays is content's (dolls.json); no reference picks it, so
// mork's own tests hold it (core/tests/doll_gaits.rs, D-BRIC4XEFD4VCJ7SO).

import fs from 'node:fs';
import path from 'node:path';
import * as ref from './reference.mjs';

/** @typedef {import('./reference.mjs').Pose} Pose */
/** @typedef {import('./reference.mjs').DollEntry} DollEntry */
/** @typedef {[number, number]} Range A joint's limits on one axis, least and most, in degrees. */
/** @typedef {{ id: string, pronates?: boolean, limits: { flex: Range, twist: Range, abduct: Range }, bind: { part: string } }} DollBone */
/** @typedef {{ bones: DollBone[], doll: unknown }} Rig */
/** @typedef {{ bone: string, at: number[] }} Eye The eye as a point in a bone's frame. */
/** @typedef {DollEntry & { rigPath: string, motions: { id: string, path: string }[] }} Doll A doll the kinds are drawn as. */

/** @typedef {import('./reference.mjs').Transform} Transform */
/** @typedef {unknown} Rotation A joint's rotation as the kinematics hold it, which only they read. */

// The parts of skelly-assets' modules this file calls, as the imports below are cast to (see reference.mjs).

/**
 * @typedef {{
 *   jointRotation: (bone: DollBone, angles: number[]) => Rotation,
 *   jointAngles: (bone: DollBone, rotation: Rotation) => number[],
 *   clampJointAngles: (bone: DollBone, angles: number[]) => number[],
 *   rotAxis: (axis: number[], degrees: number) => Rotation,
 *   boneTransforms: (bones: DollBone[], pose: Pose) => Map<string, Transform>,
 *   applyPoint: (transform: Transform, at: number[]) => number[],
 * }} KinematicsApi site/kinematics.mjs
 */
/**
 * @typedef {{
 *   restMeshes: (
 *     rig: Rig,
 *     doll: unknown,
 *     meshesOf: () => { part: string, positions: number[], indices: number[] }[],
 *   ) => { body: { bone: string, mesh: { positions: number[] } }[] },
 * }} DollRigApi tools/dollRig.mjs
 */

const kinematics = /** @type {KinematicsApi} */ (await import(path.join(ref.ASSETS, 'site/kinematics.mjs')));
const dollRig = /** @type {DollRigApi} */ (await import(path.join(ref.ASSETS, 'tools/dollRig.mjs')));

// The bone that carries the eye and the bust's anchors it sits between (core/src/actors/doll.rs, HEAD_BONE and
// EYE_ANCHORS), and where an asset pack keeps its things' index (core/src/actors/manifest.rs, THINGS_INDEX).
const HEAD_BONE = 'head';
const EYE_ANCHORS = ['eye_left', 'eye_right'];
const THINGS_INDEX = 'things/index.json';

/**
 * The times and seeds a stance's oscillators are sampled at, as the mob's motion cases are.
 * @type {[number, number][]}
 */
const STANCE_SAMPLES = [
  [0, 0],
  [0.7, 17],
  [3.3, 4093],
  [25, 250],
  [601.25, 123456],
];

/** @param {string} file */
const read = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));

/**
 * Where in a joint's limits its turns are sampled, as a share of each range (flex, twist, abduct).
 * @type {number[]}
 */
const WITHIN = [0.3, 0.8, 0.6];
/**
 * Degrees past its limits a joint is turned: flex above, twist below, abduct above.
 * @type {number[]}
 */
const BEYOND = [20, -15, 10];
/**
 * Turns in degrees (flex, twist, abduct) asked of every joint whatever its limits.
 * @type {number[][]}
 */
const ASKED = [
  [35, -50, 20],
  [-70, 25, -40],
];
/**
 * Degrees within which a sample's middle turn (a ball joint's twist, a pronating joint's abduct) may not come to a
 * quarter turn: the angles read back there are ill-conditioned, so V8's libm and Rust's could part beyond the
 * tolerance.
 */
const POLE_SLACK = 1e-6;
/**
 * A turn about no joint's axis, as `rotAxis(axis, degrees)`, which each joint reads in its own order.
 * @type {[number[], number]}
 */
const OFF_AXIS = [[0.3, -0.8, 0.5], 70];

/**
 * `list[at]`, for an index its caller keeps in range.
 * @template Item
 * @param {Item[]} list
 * @param {number} at
 * @returns {Item}
 */
const nth = (list, at) => {
  const item = list[at];
  if (item === undefined) throw new Error(`no item ${at} in a list of ${list.length}`);
  return item;
};

/**
 * A joint's samples: a rotation, with the turns it was built from where it was built from turns, and what the joint
 * reads of it and holds it to (site/kinematics.mjs: `jointRotation`, `jointAngles`, and `held`'s
 * `jointRotation(clampJointAngles(jointAngles))`).
 * @param {DollBone} bone
 */
const jointSamples = (bone) => {
  const { flex, twist, abduct } = bone.limits;
  const limits = [flex, twist, abduct];
  const within = limits.map(([least, most], i) => least + (most - least) * nth(WITHIN, i));
  const beyond = limits.map(([least, most], i) => (nth(BEYOND, i) > 0 ? most : least) + nth(BEYOND, i));
  const built = [within, beyond, ...ASKED].map((angles) => {
    const middle = nth(angles, bone.pronates ? 2 : 1);
    if (Math.abs(Math.abs(middle) - 90) < POLE_SLACK) {
      throw new Error(`doll joint ${bone.id}: sample ${angles} turns its middle axis a quarter turn, ill read back`);
    }
    return { angles, rotation: kinematics.jointRotation(bone, angles) };
  });
  /** @type {{ angles?: number[], rotation: unknown }[]} */
  const samples = [...built, { rotation: kinematics.rotAxis(...OFF_AXIS) }];
  return samples.map(({ angles, rotation }) => {
    const angleRead = kinematics.jointAngles(bone, rotation);
    const held = kinematics.jointRotation(bone, kinematics.clampJointAngles(bone, angleRead));
    return { ...(angles && { angles }), rotation, expected: { angles: angleRead, held } };
  });
};

/**
 * Per bone in rig order: r (9) then t (3), rest to posed.
 * @param {DollBone[]} bones
 * @param {Pose} pose
 */
const world = (bones, pose) => {
  const transforms = kinematics.boneTransforms(bones, pose);
  return bones.map((bone) => {
    const { r, t } = ref.transformOf(transforms, bone.id);
    return [...r, ...t];
  });
};

/**
 * The eye at rest in the doll's frame: the bust's eye anchors' midpoint, in the bust's model frame, placed as the head
 * bone's site places the bust, by the reference's own placing (tools/dollRig.mjs, restMeshes). The midpoint stands in
 * for every part's mesh, so the head bone's copy of it is the eye.
 * @param {Doll} doll
 * @param {Rig} rig
 * @returns {Eye}
 */
const restEye = (doll, rig) => {
  /** @type {{ id: string, anchors?: Record<string, number[]> }[]} */
  const things = read(path.join(ref.UNPACKED, doll.pack, THINGS_INDEX));
  const bust = things.find((thing) => thing.id === doll.models.bust);
  const [left, right] = EYE_ANCHORS.map((name) => bust?.anchors?.[name]);
  if (!left || !right) throw new Error(`doll ${doll.id}: the bust has no ${EYE_ANCHORS.join(' and ')} anchors`);
  const mid = left.map((at, i) => (at + nth(right, i)) / 2);
  const parts = [...new Set(rig.bones.map((bone) => bone.bind.part))];
  const meshesOf = () => parts.map((part) => ({ part, positions: mid, indices: [] }));
  const { body } = dollRig.restMeshes(rig, rig.doll, meshesOf);
  const head = body.find(({ bone }) => bone === HEAD_BONE);
  if (!head) throw new Error(`doll ${doll.id}: the rig has no bone ${HEAD_BONE}`);
  return { bone: HEAD_BONE, at: head.mesh.positions };
};

/**
 * @param {DollBone[]} bones
 * @param {Pose} pose
 * @param {Eye} eye
 */
const eyeIn = (bones, pose, eye) =>
  kinematics.applyPoint(ref.transformOf(kinematics.boneTransforms(bones, pose), eye.bone), eye.at);

/**
 * The doll's cases, each with what the reference makes of it.
 * @param {Doll} doll
 */
const dollCases = (doll) => {
  /** @type {Rig} */
  const rig = read(doll.rigPath);
  const { bones } = rig;
  /** @type {Pose} */
  const rest = { root: [0, 0, 0], rotations: {} };
  const eye = restEye(doll, rig);
  /** @type {{ kind: string, [field: string]: unknown }[]} */
  const cases = [
    { kind: 'rest', expected: { root: rest.root, world: world(bones, rest) } },
    { kind: 'eye', expected: { at: eye.at } },
    {
      kind: 'joints',
      bones: bones.map((bone) => ({ bone: bone.id, pronates: Boolean(bone.pronates), samples: jointSamples(bone) })),
    },
  ];
  for (const motions of doll.motions) {
    const { clips } = read(motions.path);
    for (const [name, clip] of Object.entries(clips)) {
      if (!clip.base || !Array.isArray(clip.motion)) continue;
      const clipName = `${motions.id}/${name}`;
      const base = ref.decodeFrame(clip.base);
      for (const [time, seed] of STANCE_SAMPLES) {
        const pose = ref.applyMotion(base, clip.motion, time, seed);
        const expected = { root: pose.root, world: world(bones, pose) };
        cases.push({ kind: 'stance', clip: clipName, time, seed, expected });
      }
      cases.push({ kind: 'standingEye', clip: clipName, expected: { at: eyeIn(bones, base, eye) } });
    }
  }
  if (!cases.some((c) => c.kind === 'stance')) throw new Error(`doll ${doll.id}: its motions hold no stance`);
  return { doll: doll.id, assetPack: doll.pack, cases };
};

/** Every doll's cases, for dolls.json. */
export const dolls = () => ref.DOLLS.map(dollCases);
