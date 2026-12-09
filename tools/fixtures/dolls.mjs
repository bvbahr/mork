// The doll cases (slice/avatar, task doll-load): each doll a kind is drawn as, posed by skelly-assets' own doll
// kinematics (site/kinematics.mjs, boneTransforms) from the release's rig and motions files, the files the core loads.
// They hold what does not hang on which clip plays a role: the rig at rest, every stance's base with its oscillators
// over it, the eye, at rest and standing in each stance's base, and every bone's joint, read, built and held in its own
// order (a forearm twists last, `pronates`). A clip a role plays is content's (dolls.json); no reference picks it, so
// mork's own tests hold it (core/tests/doll_gaits.rs, D-BRIC4XEFD4VCJ7SO).

import fs from 'node:fs';
import path from 'node:path';
import * as ref from './reference.mjs';

const kinematics = await import(path.join(ref.ASSETS, 'site/kinematics.mjs'));
const dollRig = await import(path.join(ref.ASSETS, 'tools/dollRig.mjs'));

// The bone that carries the eye and the bust's anchors it sits between (core/src/actors/doll.rs, HEAD_BONE and
// EYE_ANCHORS), and where an asset pack keeps its things' index (core/src/actors/manifest.rs, THINGS_INDEX).
const HEAD_BONE = 'head';
const EYE_ANCHORS = ['eye_left', 'eye_right'];
const THINGS_INDEX = 'things/index.json';

/** The times and seeds a stance's oscillators are sampled at, as the mob's motion cases are. */
const STANCE_SAMPLES = [
  [0, 0],
  [0.7, 17],
  [3.3, 4093],
  [25, 250],
  [601.25, 123456],
];

const read = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));

/** Where in a joint's limits its turns are sampled, as a share of each range (flex, twist, abduct). */
const WITHIN = [0.3, 0.8, 0.6];
/** Degrees past its limits a joint is turned: flex above, twist below, abduct above. */
const BEYOND = [20, -15, 10];
/** Turns in degrees (flex, twist, abduct) asked of every joint whatever its limits. */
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
/** A turn about no joint's axis, as `rotAxis(axis, degrees)`, which each joint reads in its own order. */
const OFF_AXIS = [[0.3, -0.8, 0.5], 70];

/**
 * A joint's samples: a rotation, with the turns it was built from where it was built from turns, and what the joint
 * reads of it and holds it to (site/kinematics.mjs: `jointRotation`, `jointAngles`, and `held`'s
 * `jointRotation(clampJointAngles(jointAngles))`).
 */
const jointSamples = (bone) => {
  const { flex, twist, abduct } = bone.limits;
  const limits = [flex, twist, abduct];
  const within = limits.map(([least, most], i) => least + (most - least) * WITHIN[i]);
  const beyond = limits.map(([least, most], i) => (BEYOND[i] > 0 ? most : least) + BEYOND[i]);
  const built = [within, beyond, ...ASKED].map((angles) => {
    const middle = angles[bone.pronates ? 2 : 1];
    if (Math.abs(Math.abs(middle) - 90) < POLE_SLACK) {
      throw new Error(`doll joint ${bone.id}: sample ${angles} turns its middle axis a quarter turn, ill read back`);
    }
    return { angles, rotation: kinematics.jointRotation(bone, angles) };
  });
  const samples = [...built, { rotation: kinematics.rotAxis(...OFF_AXIS) }];
  return samples.map(({ angles, rotation }) => {
    const angleRead = kinematics.jointAngles(bone, rotation);
    const held = kinematics.jointRotation(bone, kinematics.clampJointAngles(bone, angleRead));
    return { ...(angles && { angles }), rotation, expected: { angles: angleRead, held } };
  });
};

/** Per bone in rig order: r (9) then t (3), rest to posed. */
const world = (bones, pose) => {
  const transforms = kinematics.boneTransforms(bones, pose);
  return bones.map((bone) => {
    const { r, t } = transforms.get(bone.id);
    return [...r, ...t];
  });
};

/**
 * The eye at rest in the doll's frame: the bust's eye anchors' midpoint, in the bust's model frame, placed as the head
 * bone's site places the bust, by the reference's own placing (tools/dollRig.mjs, restMeshes). The midpoint stands in
 * for every part's mesh, so the head bone's copy of it is the eye.
 */
const restEye = (doll, rig) => {
  const things = read(path.join(ref.UNPACKED, doll.pack, THINGS_INDEX));
  const bust = things.find((thing) => thing.id === doll.models.bust);
  const [left, right] = EYE_ANCHORS.map((name) => bust?.anchors?.[name]);
  if (!left || !right) throw new Error(`doll ${doll.id}: the bust has no ${EYE_ANCHORS.join(' and ')} anchors`);
  const mid = left.map((at, i) => (at + right[i]) / 2);
  const parts = [...new Set(rig.bones.map((bone) => bone.bind.part))];
  const meshesOf = () => parts.map((part) => ({ part, positions: mid, indices: [] }));
  const { body } = dollRig.restMeshes(rig, rig.doll, meshesOf);
  const head = body.find(({ bone }) => bone === HEAD_BONE);
  if (!head) throw new Error(`doll ${doll.id}: the rig has no bone ${HEAD_BONE}`);
  return { bone: HEAD_BONE, at: head.mesh.positions };
};

const eyeIn = (bones, pose, eye) => kinematics.applyPoint(kinematics.boneTransforms(bones, pose).get(eye.bone), eye.at);

/** The doll's cases, each with what the reference makes of it. */
const dollCases = (doll) => {
  const rig = read(doll.rigPath);
  const { bones } = rig;
  const rest = { root: [0, 0, 0], rotations: {} };
  const eye = restEye(doll, rig);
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
