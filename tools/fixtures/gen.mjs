// Writes the conformance fixtures: `node gen.mjs <out dir> <mob build dir> <generator digest>`, the mobs first built
// into the latter from the pinned skelly-assets checkout. scripts/fixtures.sh takes the digest, which it also keys the
// kept set on, so the digest is taken in one place.
//
//   manifest.json        the pinned reference's tags and commits, the generator's digest, node's version, each mob's
//                        role clip paths, and the case counts
//   mobs/<name>.body.json, mobs/<name>.clips.json
//                        the inputs the composer reads, in skelly-assets' built format, minus the voxel lists
//   mobs/<name>.glb      the real mobs' meshes, as skelly-assets ships them, for the client
//   low.json             layer 1: clip sampling, oscillators, overlays, ground fit, blends, head yaw
//   orchestrated.json    layer 2: whole humanoid poses from game inputs
//   dolls.json           the dolls the kinds are drawn as, from the release's files: the rig at rest, each stance
//                        sampled, the eye, and every bone's joint in its own order (dolls.mjs)
//
// Everything expected comes from skelly-assets' JavaScript (reference.mjs, dolls.mjs). The orchestrated cases are
// also composed by skelly's own `posedActor`, and the generator fails if the two disagree.

import fs from 'node:fs';
import path from 'node:path';
import { lowLevelCases, mobNamed, orchestratedCases } from './cases.mjs';
import { dolls as dollCases } from './dolls.mjs';
import * as ref from './reference.mjs';

/** @typedef {import('./reference.mjs').Mob} Mob */
/** @typedef {import('./reference.mjs').Input} Input */
/** @typedef {import('./reference.mjs').BuiltMob} BuiltMob */
/** @typedef {import('./reference.mjs').Body} Body */
/** @typedef {import('./reference.mjs').Clip} Clip */
/** @typedef {import('./cases.mjs').Mobs} Mobs */
/** @typedef {import('./cases.mjs').LowCase} LowCase */

const [out, built, generator] = process.argv.slice(2);
if (!out || !built || !generator) throw new Error('usage: node gen.mjs <out dir> <mob build dir> <generator digest>');

const REAL = ref.KINDS;
/** The mob the synthetic one is made from, built whether or not a kind draws it. */
const SYNTHETIC_FROM = 'shambler';
const SYNTHETIC = `${SYNTHETIC_FROM}-synthetic`;
const SK_AGREEMENT = 1e-12;

/**
 * What the composer reads of a built body.
 * @param {Body} body
 */
const trimBody = ({ type, bodyPlan, scale, voxelSize, bones, extents, groundContactBones, lookAt }) => ({
  type,
  bodyPlan,
  scale,
  voxelSize,
  bones: bones.map(({ id, parent, head, tail, frame, limits }) => ({ id, parent, head, tail, frame, limits })),
  extents,
  groundContactBones,
  lookAt,
});

/**
 * The shambler with the content paths real humanoids do not reach: a head with a joint frame and limits (the
 * yaw clamp), a walk with uneven key phases and per-move easing, and a finite pose clip.
 * @param {BuiltMob} built
 * @returns {BuiltMob}
 */
const synthesise = ({ body, clips }) => {
  const synthBody = structuredClone(body);
  const head = synthBody.bones.find((bone) => bone.id === 'head');
  if (!head) throw new Error('the mob has no head bone to give a joint frame');
  head.frame = ref.frameAbout(head, [1, 0, 0]);
  head.limits = { flex: [-30, 30], twist: [-20, 20], abduct: [-15, 15] };
  const synthClips = structuredClone(clips);
  const walk = ref.clipAt(synthClips.standing, ref.rolePath(synthClips.standing, 'walk'));
  const frames = walk.frames.length;
  walk.keyPhases = walk.frames.map((_, k) => (k / frames) ** 1.3);
  walk.easing = walk.frames.map((_, k) => ['minimum-jerk', 'ease-in', 'ease-out'][k % 3]);
  synthClips.standing.walkOnce = {
    ...structuredClone(walk),
    loop: false,
    durationSimSeconds: 1.2,
    keyPhases: walk.frames.map((_, k) => (k / (frames - 1)) ** 1.5),
    easing: 'ease-out',
    cycles: undefined,
    strideMetres: undefined,
    idleBlendSpeed: undefined,
  };
  return { body: synthBody, clips: synthClips };
};

/** @returns {Mobs} */
const load = () => {
  ref.buildMobs([...new Set([...REAL, SYNTHETIC_FROM])], built);
  /** @type {Record<string, Mob>} */
  const byName = {};
  for (const name of REAL) byName[name] = ref.prepare(ref.readMob(built, name));
  byName[SYNTHETIC] = ref.prepare(synthesise(ref.readMob(built, SYNTHETIC_FROM)));
  return { real: REAL, synthetic: SYNTHETIC, all: [...REAL, SYNTHETIC], byName };
};

// ---- expected values ----

/**
 * @param {number} seed
 * @param {number} salt
 */
const phaseFor = (seed, salt) => {
  const h = Math.sin(seed * 12.9898 + salt * 78.233) * 43_758.5453;
  return (h - Math.floor(h)) * 2 * Math.PI;
};

/**
 * @param {Clip} clip
 * @param {number} cursor
 */
const sample = (clip, cursor) => ref.decodeFrame(ref.sampleClip(clip, cursor));

/**
 * @param {Mob} mob
 * @param {number} cursor
 */
const walked = (mob, cursor) => sample(ref.role(mob, 'walk'), cursor);

/**
 * @param {Mobs} mobs
 * @param {LowCase} spec
 */
const expectLow = (mobs, spec) => {
  if (spec.kind === 'phase') return { value: phaseFor(spec.seed, spec.salt) };
  if (spec.kind === 'flinchSide') return { value: ref.flinchSideForId(spec.id) };
  const mob = mobNamed(mobs, spec.mob);
  const set = mob.clips.standing;
  switch (spec.kind) {
    case 'clip':
      return ref.poseOutput(mob, sample(ref.clipAt(set, spec.clip), spec.cursor));
    case 'motion': {
      const { base, motion } = set.idle[spec.stance];
      return ref.poseOutput(mob, ref.applyMotion(ref.decodeFrame(base), motion, spec.time, spec.seed));
    }
    case 'overlay': {
      const base = ref.idleBase(mob, 0);
      const clip = ref.role(mob, spec.role);
      return ref.poseOutput(mob, ref.applyOverlay(mob.body, base, clip, spec.time, spec.side, 'standing'));
    }
    case 'ground':
      return { value: ref.groundOffset(mob.body.bones, mob.extents, walked(mob, spec.cursor).rotations, spec.smoothing) };
    case 'walkToIdle': {
      const idle = ref.applyMotion(ref.idleBase(mob, spec.stanceWeight), set.idle.slack.motion, 1.5, 9);
      const speed = ref.role(mob, 'walk').idleBlendSpeed;
      return ref.poseOutput(mob, ref.walkToIdle(walked(mob, spec.cursor), idle, spec.speed, speed));
    }
    case 'headYaw':
      return ref.poseOutput(mob, ref.applyHeadYaw(mob.body, walked(mob, spec.cursor), spec.headYaw));
    default:
      throw new Error(`unknown case kind ${/** @type {LowCase} */ (spec).kind}`);
  }
};

// ---- skelly's own runtime composer as a second opinion ----

/**
 * The part of skelly's actorPose.ts this file calls, as the import below is cast to (see reference.mjs).
 * @typedef {{
 *   posedActor: (actor: {
 *     figure: { body: Body, clips: unknown },
 *     position: number[],
 *     facing: number[],
 *     severed: string[],
 *     blockSize: number,
 *   } & Input) => { transforms: Map<string, import('./reference.mjs').Transform> },
 * }} SkellyApi
 */
const skelly = /** @type {SkellyApi} */ (await import(path.join(ref.SKELLY, 'packages/engine/src/core/actorPose.ts')));

// skelly's posedActor reads each role at its key from before skelly-assets 0.16.0 (`walk`, `attack`, `flinch`), not
// among a group's choices, so it is given the same clips filed there: what it checks is the composition, not the lookup.
/** @param {Mob} mob */
const filedForSkelly = (mob) => ({
  ...mob.clips,
  standing: { ...mob.clips.standing, ...Object.fromEntries(Object.entries(mob.roles).map(([role, { clip }]) => [role, clip])) },
});

/**
 * @param {Mob} mob
 * @param {Input} input
 * @returns {number[][]}
 */
const skellyWorld = (mob, input) => {
  const posed = skelly.posedActor({
    figure: { body: mob.body, clips: filedForSkelly(mob) },
    position: [0, 0, 0],
    facing: [0, 0, 1],
    severed: [],
    blockSize: 1,
    ...input,
  });
  return mob.body.bones.map((bone) => {
    const { r, t } = ref.transformOf(posed.transforms, bone.id);
    return [...r, ...t];
  });
};

/**
 * @param {number[][]} a
 * @param {number[][]} b
 */
const maxDifference = (a, b) => {
  const [flatA, flatB] = [a.flat(), b.flat()];
  if (flatA.length !== flatB.length) throw new Error(`${flatA.length} values against ${flatB.length}`);
  return Math.max(...flatA.map((x, i) => Math.abs(x - /** @type {number} */ (flatB[i]))));
};

// ---- write ----

// The set is made beside `out` and replaces it whole only once made, so a failed run leaves the last good set, or none.
const making = `${out}.partial`;
fs.rmSync(making, { recursive: true, force: true });

/**
 * @param {string} file
 * @param {unknown} value
 */
const write = (file, value) => {
  fs.mkdirSync(path.dirname(path.join(making, file)), { recursive: true });
  fs.writeFileSync(path.join(making, file), JSON.stringify(value));
};

const mobs = load();
for (const name of mobs.all) {
  write(`mobs/${name}.body.json`, trimBody(mobNamed(mobs, name).body));
  write(`mobs/${name}.clips.json`, mobNamed(mobs, name).clips);
}
for (const name of mobs.real) {
  fs.copyFileSync(ref.meshPath(built, name), path.join(making, `mobs/${name}.glb`));
}

const low = lowLevelCases(mobs).map((spec) => ({ ...spec, expected: expectLow(mobs, spec) }));
write('low.json', low);

let worst = 0;
const orchestrated = orchestratedCases(mobs, { real: 80, synthetic: 60 }).map(({ mob: name, input }) => {
  const mob = mobNamed(mobs, name);
  const expected = ref.poseOutput(mob, ref.humanoidPose(mob, input));
  if (name !== mobs.synthetic) {
    worst = Math.max(worst, maxDifference(expected.world, skellyWorld(mob, input)));
  }
  return { mob: name, input, expected: { root: expected.root, world: expected.world } };
});
if (worst > SK_AGREEMENT) throw new Error(`skelly's posedActor differs from the skelly-assets composition by ${worst}`);
write('orchestrated.json', orchestrated);

const dolls = dollCases();
write('dolls.json', dolls);

write('manifest.json', {
  reference: ref.PINNED,
  generator,
  node: process.version,
  mobs: mobs.all,
  meshes: mobs.real,
  synthetic: [SYNTHETIC],
  roles: Object.fromEntries(
    mobs.all.map((name) => [
      name,
      Object.fromEntries(Object.entries(mobNamed(mobs, name).roles).map(([role, { path: clipPath }]) => [role, clipPath])),
    ]),
  ),
  dolls: dolls.map(({ doll }) => doll),
  counts: { low: low.length, orchestrated: orchestrated.length, dolls: dolls.map(({ cases }) => cases.length) },
  posedActorAgreement: worst,
});
fs.rmSync(out, { recursive: true, force: true });
fs.renameSync(making, out);
const dollCount = dolls.reduce((sum, { cases }) => sum + cases.length, 0);
console.log(
  `fixtures: ${low.length} low-level, ${orchestrated.length} orchestrated, ${dollCount} doll; ` +
    `skelly posedActor agrees within ${worst}`,
);
