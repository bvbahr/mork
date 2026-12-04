// The reference composer: skelly-assets' own JavaScript (tools/actorCompose.mjs and the mobgen
// primitives it imports), run headlessly by node's type stripping. Only the orchestration order (which
// layer applies when) is written here, because skelly-assets ships the layers and leaves the order to its
// game; it follows skelly's humanoidPose and is checked against skelly's own posedActor by the generator.

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

// Where the sources are checked out is the host's business: no repo file names a host path.
const required = (name, what) => {
  const value = process.env[name];
  if (!value) throw new Error(`set ${name} to ${what}`);
  return value;
};
export const ASSETS = required('SKELLY_ASSETS', 'a skelly-assets checkout at the pinned tag (see manifest.json)');
export const SKELLY = required('SKELLY', "a skelly checkout, whose engine's posedActor cross-checks the reference");
export const PACK = 'skelly.bestiary';

// The composer's modules import Jsonnet outputs (made by the model build) and the mobs come from the mob build;
// skelly-assets ignores both, so a fresh checkout has neither until both builds have run.
if (!fs.existsSync(path.join(ASSETS, 'built', PACK, 'actors'))) {
  const run = (script) => path.join(ASSETS, 'tools', script);
  throw new Error(`${ASSETS} has no built mobs: run ${run('build_models.sh')}, then ${run('build_mobs.sh')}, once`);
}

const tools = path.join(ASSETS, 'tools');
const compose = await import(path.join(tools, 'actorCompose.mjs'));
const gait = await import(path.join(tools, 'packages/mobgen/src/mob/gait.ts'));
const poseTs = await import(path.join(tools, 'packages/mobgen/src/core/pose.ts'));
const joints = await import(path.join(tools, 'packages/mobgen/src/core/joints.ts'));
const clipFrames = await import(path.join(ASSETS, 'site/clipFrames.mjs'));
const mathTs = await import(path.join(tools, 'packages/mobgen/src/core/math.ts'));

export const { sampleClip, decodeFrame, applyMotion, applyOverlay, applyHeadYaw, walkToIdle } = compose;
export const { groundOffset, GROUND_SMOOTHING } = gait;
export const { boneTransforms, blendPose } = poseTs;
export const { frameAbout } = joints;
export const { IDENTITY_M } = mathTs;
export const { sampleOverlay } = compose;
export const { slerp } = clipFrames;

const TAU = 2 * Math.PI;

/** The pinned tag and commit of the skelly-assets checkout the fixtures come from. */
export const assetsVersion = () => {
  const git = (...args) => execFileSync('git', ['-C', ASSETS, ...args], { encoding: 'utf8' }).trim();
  return { tag: git('describe', '--tags', '--exact-match'), commit: git('rev-parse', 'HEAD') };
};

/** The mob's static mesh, each vertex's bone in TEXCOORD_1.x. */
export const meshPath = (name) => path.join(ASSETS, 'built', PACK, 'assets/models/actors', `${name}.glb`);

export const readMob = (name) => {
  const dir = path.join(ASSETS, 'built', PACK, 'actors');
  return {
    body: JSON.parse(fs.readFileSync(path.join(dir, `${name}.body.json`), 'utf8')),
    clips: JSON.parse(fs.readFileSync(path.join(dir, `${name}.clips.json`), 'utf8')),
  };
};

/** A mob ready to compose: parsed body and clips, and the extents as the ordered map the composer reads. */
export const prepare = ({ body, clips }) => ({
  body,
  clips,
  extents: new Map(Object.entries(body.extents)),
});

const standing = (mob) => mob.clips.standing;

// ---- the derivations skelly's actorPose makes from game inputs ----

const attackElapsed = ({ attackWait, attackCooldown, attackWindup, attackWindupSeconds }) => {
  if (attackWait !== undefined && attackCooldown !== undefined) {
    return attackWait > 0 ? Math.max(0, attackCooldown - attackWait) : undefined;
  }
  return attackWindup > 0 ? attackWindupSeconds - attackWindup : undefined;
};

export const attackClipTime = (input, clip) => {
  const elapsed = attackElapsed(input);
  if (elapsed === undefined) return undefined;
  const time = Math.max(0, clip.hitAtSimSeconds - input.attackWindupSeconds) + elapsed;
  return time <= clip.durationSimSeconds ? time : undefined;
};

export const targetStanceWeight = (input, mob) => (input.chasing || input.attackWindup > 0 ? 1 : attackClipTime(input, standing(mob).attack) === undefined ? 0 : 1);

export const flinchSideForId = (id) => {
  let h = (id ^ 0x5b_ad_c0_de) >>> 0;
  h = Math.imul(h ^ (h >>> 15), 0x2c_1b_3c_6d) >>> 0;
  h = (h ^ (h >>> 12)) >>> 0;
  return (h % 2000) / 1000 - 1;
};

// ---- the layers, in humanoidPose's order ----

const walkCursor = (gaitPhase, cycles) => (((gaitPhase / (TAU * cycles)) % 1) + 1) % 1;

const fit = (mob, rotations) => groundOffset(mob.body.bones, mob.extents, rotations, GROUND_SMOOTHING);

const walkFrame = (mob, input) => {
  const walk = standing(mob).walk;
  const { root, rotations } = decodeFrame(sampleClip(walk, walkCursor(input.gaitPhase, walk.cycles)));
  return { root: [root[0], fit(mob, rotations), root[2]], rotations };
};

export const idleBase = (mob, stanceWeight) => {
  const { idle } = standing(mob);
  return blendPose(decodeFrame(idle.slack.base), decodeFrame(idle.aggravated.base), stanceWeight);
};

const stanceMotion = (mob, stanceWeight) => {
  const { idle } = standing(mob);
  return stanceWeight < 0.5 ? idle.slack.motion : idle.aggravated.motion;
};

const standingLocomotion = (mob, input, stanceWeight) => {
  const idlePose = applyMotion(
    idleBase(mob, stanceWeight),
    stanceMotion(mob, stanceWeight),
    input.idleTime ?? 0,
    input.id ?? input.seed,
  );
  if (input.speed <= 0) return idlePose;
  const walk = standing(mob).walk;
  return walkToIdle(walkFrame(mob, input), idlePose, input.speed, walk.idleBlendSpeed);
};

/** The humanoid pose for one actor's game inputs: walk into idle, attack, head yaw, flinch. */
export const humanoidPose = (mob, input) => {
  const set = standing(mob);
  const stanceWeight = input.stanceWeight ?? targetStanceWeight(input, mob);
  const walked = standingLocomotion(mob, input, stanceWeight);
  const attackTime = attackClipTime(input, set.attack);
  const attacked =
    attackTime === undefined ? walked : applyOverlay(mob.body, walked, set.attack, attackTime, 0, 'standing');
  const gazed = applyHeadYaw(mob.body, attacked, input.headYaw);
  return input.hitFlinchTime === undefined
    ? gazed
    : applyOverlay(mob.body, gazed, set.flinch, input.hitFlinchTime, flinchSideForId(input.id ?? 0), 'standing');
};

// ---- output shapes ----

/** Per bone in body order: the rotation matrix, with an absent rotation as the identity. */
export const denseRotations = (mob, pose) => mob.body.bones.map((bone) => [...(pose.rotations[bone.id] ?? IDENTITY_M)]);

/** Per bone in body order: r (9) then t (3), rest to posed. */
export const world = (mob, pose) => {
  const transforms = boneTransforms(mob.body.bones, pose);
  return mob.body.bones.map((bone) => {
    const { r, t } = transforms.get(bone.id);
    return [...r, ...t];
  });
};

export const poseOutput = (mob, pose) => ({
  root: [...pose.root],
  rotations: denseRotations(mob, pose),
  world: world(mob, pose),
});
