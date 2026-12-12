// The reference composer: skelly-assets' own JavaScript (tools/actorCompose.mjs and the mobgen
// primitives it imports), run headlessly by node's type stripping. Only the orchestration order (which
// layer applies when) is written here, because skelly-assets ships the layers and leaves the order to its
// game; it follows skelly's humanoidPose and is checked against skelly's own posedActor by the generator.
//
// The mobs are built here, from the checkout at the pinned release, never read from the checkout's built/ folder:
// that folder is ignored, so nothing says which release or which sources made it.

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';

// skelly-assets' modules are imported by a computed path and so are untyped: what this generator and its cases
// read of them is typed here, once, as the shapes the built mobs and the composer hold.

/** @typedef {'walk' | 'attack' | 'flinch'} Role The clips a mob plays by role. */
/** @typedef {{ id: string, parent: string | null, head: number[], tail: number[], frame?: unknown, limits?: unknown }} Bone */
/**
 * A built body, in skelly-assets' format.
 * @typedef {{
 *   type: string,
 *   bodyPlan: unknown,
 *   scale: unknown,
 *   voxelSize: unknown,
 *   bones: Bone[],
 *   extents: Record<string, unknown>,
 *   groundContactBones: unknown,
 *   lookAt: unknown,
 * }} Body
 */
/**
 * A role's clip: skelly-assets' frames and timing, and whatever else the format carries.
 * @typedef {{
 *   frames: unknown[],
 *   durationSimSeconds: number,
 *   hitAtSimSeconds: number,
 *   cycles: number,
 *   idleBlendSpeed: number,
 * } & Record<string, unknown>} Clip
 */
/** @typedef {{ root: [number, number, number], rotations: Record<string, number[]> }} Pose */
/** @typedef {{ base: unknown, motion: unknown }} Idle One stance's idle: its base pose and its oscillators. */
/**
 * A stance's set. `walkOnce` is the synthetic mob's finite walk, which has no cycles.
 * @typedef {{
 *   idle: { slack: Idle, aggravated: Idle },
 *   walkOnce?: { frames: unknown[], durationSimSeconds: number } & Record<string, unknown>,
 * } & Record<string, unknown>} Standing
 */
/** @typedef {{ standing: Standing } & Record<string, unknown>} Clips */
/** @typedef {{ body: Body, clips: Clips }} BuiltMob A mob as the mob build wrote it. */
/** @typedef {BuiltMob & { extents: Map<string, unknown>, roles: Record<Role, { path: string, clip: Clip }> }} Mob */
/** @typedef {{ id: string, pack: string, rig: string, models: { bust: string } }} DollEntry A doll the manifest lists. */
/** @typedef {{ id: string, pack: string, rig: string, path: string }} MotionsEntry The motions a rig plays. */
/**
 * One actor's game inputs, as the game passes them; a field left undefined is omitted.
 * @typedef {{
 *   id?: number | undefined,
 *   seed: number,
 *   gaitPhase: number,
 *   speed: number,
 *   chasing: boolean,
 *   idleTime?: number | undefined,
 *   stanceWeight?: number | undefined,
 *   headYaw: number,
 *   attackWindup: number,
 *   attackWindupSeconds: number,
 *   attackCooldown?: number,
 *   attackWait?: number,
 *   hitFlinchTime?: number,
 * }} Input
 */

/** @typedef {{ r: number[], t: number[] }} Transform A bone's rotation matrix (9) and translation (3). */
/** @typedef {unknown} Frame A clip's frame as skelly-assets encodes it, which only `decodeFrame` reads. */

// The parts of skelly-assets' modules this generator calls, as the imports below are cast to: the checkout's own
// code is not checked, so a call that its signatures would refuse is refused here instead.

/**
 * @typedef {{
 *   sampleClip: (clip: Clip, cursor: number) => Frame,
 *   decodeFrame: (frame: Frame) => Pose,
 *   applyMotion: (base: Pose, motion: unknown, time: number, seed: number) => Pose,
 *   applyOverlay: (body: Body, pose: Pose, clip: Clip, time: number, side: number, set: string) => Pose,
 *   applyHeadYaw: (body: Body, pose: Pose, yaw: number) => Pose,
 *   walkToIdle: (walk: Pose, idle: Pose, speed: number, blendSpeed: number) => Pose,
 * }} ComposeApi tools/actorCompose.mjs
 */
/**
 * @typedef {{
 *   groundOffset: (bones: Bone[], extents: Map<string, unknown>, rotations: Pose['rotations'], smoothing: number) => number,
 *   GROUND_SMOOTHING: number,
 * }} GaitApi mobgen's mob/gait.ts
 */
/**
 * @typedef {{
 *   boneTransforms: (bones: { id: string }[], pose: Pose) => Map<string, Transform>,
 *   blendPose: (from: Pose, to: Pose, weight: number) => Pose,
 * }} PoseApi mobgen's core/pose.ts
 */
/** @typedef {{ frameAbout: (bone: Bone, axis: number[]) => unknown }} JointsApi mobgen's core/joints.ts */
/** @typedef {{ IDENTITY_M: number[] }} MathApi mobgen's core/math.ts */
/**
 * @typedef {{
 *   nodeAt: (set: object, path: string[]) => ClipNode | undefined,
 *   clipEntries: (node: object, path: string[]) => Iterator<[string[], Clip], undefined>,
 * }} ClipFramesApi site/clipFrames.mjs
 */
/** @typedef {{ frames?: undefined } & Record<string, unknown>} ClipGroup A group of clips, which has no frames of its own. */
/** @typedef {Clip | ClipGroup} ClipNode What a path in a stance's set names: a clip, or a group of them. */
/** @typedef {{ compileJsonnetFiles: (sources: string[]) => string[] }} JsonnetApi tools/jsonnet/index.mjs */

// scripts/fixtures.sh chooses the checkouts and has checked that they are at the pin, clean and prepared.
/**
 * @param {string} name
 * @param {string} what
 * @returns {string}
 */
const required = (name, what) => {
  const value = process.env[name];
  if (!value) throw new Error(`set ${name} to ${what}: run scripts/fixtures.sh, which does`);
  return value;
};
export const ASSETS = required('SKELLY_ASSETS', 'a skelly-assets checkout at the commit reference.pin names');
export const SKELLY = required('SKELLY', "a skelly checkout, whose engine's posedActor cross-checks the reference");

/**
 * The release's asset packs as the asset tool unpacks them, with the pinned manifest it places beside them
 * (core/src/actors/manifest.rs): what a kind's model is drawn as is the manifest's to say, as it is the core's.
 */
export const UNPACKED = required('MORK_ASSETS', 'the unpacked assets, with the placed manifest beside them');
/** @type {{ dolls: DollEntry[], motions: MotionsEntry[] }} */
const manifest = JSON.parse(fs.readFileSync(path.join(UNPACKED, 'manifest.json'), 'utf8'));

/**
 * The base kinds' models in the kinds' number order, as the base set names them, each `[assetPack, name]`. A
 * kind's number is its key's rank, and the keys are ASCII, so the default sort, by UTF-16 code units, ranks them as
 * the core does.
 */
const contentDir = required('MORK_CONTENT', 'the compiled base set');
const content = JSON.parse(fs.readFileSync(path.join(contentDir, 'actors.json'), 'utf8'));
const models = Object.keys(content.kinds)
  .sort()
  .map((key) => content.kinds[key].model.split('/'));
/**
 * `entries` unless two share an id: the manifest's order never picks among entries, as in the core.
 * @template {{ id: string }} Entry
 * @param {Entry[]} entries
 * @param {string} what
 * @returns {Entry[]}
 */
const once = (entries, what) => {
  const ids = entries.map((entry) => entry.id);
  const twice = ids.find((id, at) => ids.indexOf(id) !== at);
  if (twice !== undefined) throw new Error(`manifest.json lists ${what} ${twice} more than once`);
  return entries;
};
/** @param {string[]} model A kind's model, `[assetPack, name]`. */
const dollOf = ([assetPack, name]) =>
  once(
    manifest.dolls.filter((doll) => doll.pack === assetPack && doll.id === name),
    `in asset pack ${assetPack} the doll`,
  )[0];

/**
 * The dolls the kinds are drawn as, each its manifest entry with its rig and motions files' paths in the unpacked
 * asset packs, found as `Manifest::doll_files` finds them. Their cases are dolls.mjs's.
 */
export const DOLLS = models.map(dollOf).filter((doll) => doll !== undefined).map((doll) => ({
  ...doll,
  rigPath: path.join(UNPACKED, doll.pack, doll.rig),
  motions: once(
    manifest.motions.filter((motions) => motions.pack === doll.pack && motions.rig === doll.rig),
    `in asset pack ${doll.pack} for rig ${doll.rig} the motions`,
  ).map((motions) => ({ id: motions.id, path: path.join(UNPACKED, motions.pack, motions.path) })),
}));

// The fixtures hold the mobs the client draws: every kind not drawn as a doll. The mob build makes one asset pack, so
// every mob's model must come from it.
const mobs = models.filter((model) => !dollOf(model));
const assetPacks = [...new Set(mobs.map(([assetPack]) => assetPack))];
if (assetPacks.length !== 1) {
  throw new Error(`the mobs' models come from the asset packs ${assetPacks.join(', ')}, not one`);
}
export const [ASSET_PACK] = assetPacks;
export const KINDS = mobs.map(([, name]) => name);

/** The commits reference.pin names, by repository: { tag, commit } for each. */
export const PINNED = (() => {
  const text = fs.readFileSync(path.join(import.meta.dirname, 'reference.pin'), 'utf8');
  const lines = text.split('\n').filter((line) => line.trim() && !line.startsWith('#'));
  return Object.fromEntries(
    lines.map((line) => {
      const [name, tag, commit] = line.trim().split(/\s+/);
      return [name, { tag, commit }];
    }),
  );
})();

const tools = path.join(ASSETS, 'tools');

// The mob build and the composer's modules import the Jsonnet twins of the mob models. skelly-assets ignores them, so
// twins left by another release's build would pass for this one's unless compared with what the Jsonnet compiles to.
const rebuild = `run node ${path.join(tools, 'sources.mjs')}`;
const { compileJsonnetFiles } = /** @type {JsonnetApi} */ (await import(path.join(tools, 'jsonnet/index.mjs')));

/** The mob models' twins that are not what their Jsonnet compiles to now, as paths in the checkout. */
const staleTwins = () => {
  const models = path.join(ASSETS, 'models/mobs');
  const sources = fs
    .readdirSync(models, { recursive: true, encoding: 'utf8' })
    .filter((file) => file.endsWith('.jsonnet'))
    .map((file) => path.join(models, file));
  const compiled = compileJsonnetFiles(sources);
  return sources
    .map((source) => source.replace(/\.jsonnet$/, '.json'))
    .filter((twin, at) => {
      if (!fs.existsSync(twin)) return true;
      const source = compiled[at];
      if (source === undefined) throw new Error(`the Jsonnet compile returned nothing for ${twin}`);
      return !isDeepStrictEqual(JSON.parse(fs.readFileSync(twin, 'utf8')), JSON.parse(source));
    })
    .map((twin) => path.relative(ASSETS, twin));
};
const stale = staleTwins();
if (stale.length > 0) throw new Error(`${ASSETS} has stale or missing twins (${stale.join(', ')}): ${rebuild}`);

const compose = /** @type {ComposeApi} */ (await import(path.join(tools, 'actorCompose.mjs')));
const gait = /** @type {GaitApi} */ (await import(path.join(tools, 'packages/mobgen/src/mob/gait.ts')));
const poseTs = /** @type {PoseApi} */ (await import(path.join(tools, 'packages/mobgen/src/core/pose.ts')));
const joints = /** @type {JointsApi} */ (await import(path.join(tools, 'packages/mobgen/src/core/joints.ts')));
const clipFrames = /** @type {ClipFramesApi} */ (await import(path.join(ASSETS, 'site/clipFrames.mjs')));
const mathTs = /** @type {MathApi} */ (await import(path.join(tools, 'packages/mobgen/src/core/math.ts')));

export const { sampleClip, decodeFrame, applyMotion, applyOverlay, applyHeadYaw, walkToIdle } = compose;
export const { groundOffset, GROUND_SMOOTHING } = gait;
export const { boneTransforms, blendPose } = poseTs;
export const { frameAbout } = joints;
export const { IDENTITY_M } = mathTs;

/**
 * A bone's transform in the map `boneTransforms` returns.
 * @param {Map<string, Transform>} transforms
 * @param {string} id
 */
export const transformOf = (transforms, id) => {
  const transform = transforms.get(id);
  if (!transform) throw new Error(`no transform for bone ${id}`);
  return transform;
};

const TAU = 2 * Math.PI;

/**
 * Builds the mobs `names` with the checkout's own mob build into `dir`, which then holds the asset pack as built/
 * would. The build reports on its stdout, a failed export too, so that goes to stderr, out of the generator's own
 * report.
 * @param {string[]} names
 * @param {string} dir
 */
export const buildMobs = (names, dir) => {
  execFileSync(process.execPath, [path.join(tools, 'mobs.mjs'), '--out', dir, '--no-cache', ...names], {
    stdio: ['ignore', process.stderr, 'inherit'],
  });
};

/**
 * The mob's static mesh in a mob build, each vertex's bone in TEXCOORD_1.x.
 * @param {string} dir
 * @param {string} name
 */
export const meshPath = (dir, name) => path.join(dir, ASSET_PACK, 'assets/models/actors', `${name}.glb`);

/**
 * @param {string} dir
 * @param {string} name
 * @returns {BuiltMob}
 */
export const readMob = (dir, name) => {
  const actors = path.join(dir, ASSET_PACK, 'actors');
  return {
    body: JSON.parse(fs.readFileSync(path.join(actors, `${name}.body.json`), 'utf8')),
    clips: JSON.parse(fs.readFileSync(path.join(actors, `${name}.clips.json`), 'utf8')),
  };
};

// ---- which clip plays a role ----

// A stance's set files a clip at a key, or a group of choices there (`move/trudge`, `attack/lunge-grab`); the
// standing walk is at `walk`, or among the `move` group's choices. A role plays the clip at the first of its keys the
// set has, or that group's first clip, as skelly-assets' viewer picks them (site/render.mjs, viewerClips).
/** @type {Record<Role, string[]>} */
const ROLE_KEYS = { walk: ['walk', 'move'], attack: ['attack'], flinch: ['flinch'] };

/**
 * The path of the clip `role` plays in a stance's set, its keys joined by `/`.
 * @param {Standing} set
 * @param {Role} role
 */
export const rolePath = (set, role) => {
  for (const key of ROLE_KEYS[role]) {
    const node = clipFrames.nodeAt(set, [key]);
    const first = node && clipFrames.clipEntries(node, [key]).next().value;
    if (first) return first[0].join('/');
  }
  throw new Error(`the standing set has no ${role} clip under ${ROLE_KEYS[role].join(' or ')}`);
};

/**
 * The clip at `clipPath`, its keys joined by `/`, of a stance's set.
 * @param {Standing} set
 * @param {string} clipPath
 * @returns {Clip}
 */
export const clipAt = (set, clipPath) => {
  const node = clipFrames.nodeAt(set, clipPath.split('/'));
  if (node?.frames === undefined) throw new Error(`the standing set has no clip at ${clipPath}`);
  return node;
};

/**
 * A mob ready to compose: parsed body and clips, the extents as the ordered map the composer reads, and the clip each
 * role plays with its path.
 * @param {BuiltMob} built
 * @returns {Mob}
 */
export const prepare = ({ body, clips }) => {
  const roles = Object.fromEntries(
    /** @type {Role[]} */ (Object.keys(ROLE_KEYS)).map((role) => {
      const clipPath = rolePath(clips.standing, role);
      return [role, { path: clipPath, clip: clipAt(clips.standing, clipPath) }];
    }),
  );
  return { body, clips, extents: new Map(Object.entries(body.extents)), roles: /** @type {Mob['roles']} */ (roles) };
};

/** @param {Mob} mob */
const standing = (mob) => mob.clips.standing;

/**
 * The clip a prepared mob plays for `role`.
 * @param {Mob} mob
 * @param {Role} name
 */
export const role = (mob, name) => mob.roles[name].clip;

// ---- the derivations skelly's actorPose makes from game inputs ----

/** @param {Input} input */
const attackElapsed = ({ attackWait, attackCooldown, attackWindup, attackWindupSeconds }) => {
  if (attackWait !== undefined && attackCooldown !== undefined) {
    return attackWait > 0 ? Math.max(0, attackCooldown - attackWait) : undefined;
  }
  return attackWindup > 0 ? attackWindupSeconds - attackWindup : undefined;
};

/**
 * @param {Input} input
 * @param {Clip} clip
 */
export const attackClipTime = (input, clip) => {
  const elapsed = attackElapsed(input);
  if (elapsed === undefined) return undefined;
  const time = Math.max(0, clip.hitAtSimSeconds - input.attackWindupSeconds) + elapsed;
  return time <= clip.durationSimSeconds ? time : undefined;
};

/**
 * @param {Input} input
 * @param {Mob} mob
 */
export const targetStanceWeight = (input, mob) => (input.chasing || input.attackWindup > 0 ? 1 : attackClipTime(input, role(mob, 'attack')) === undefined ? 0 : 1);

/** @param {number} id */
export const flinchSideForId = (id) => {
  let h = (id ^ 0x5b_ad_c0_de) >>> 0;
  h = Math.imul(h ^ (h >>> 15), 0x2c_1b_3c_6d) >>> 0;
  h = (h ^ (h >>> 12)) >>> 0;
  return (h % 2000) / 1000 - 1;
};

// ---- the layers, in humanoidPose's order ----

/**
 * @param {number} gaitPhase
 * @param {number} cycles
 */
const walkCursor = (gaitPhase, cycles) => (((gaitPhase / (TAU * cycles)) % 1) + 1) % 1;

/**
 * @param {Mob} mob
 * @param {Pose['rotations']} rotations
 */
const fit = (mob, rotations) => groundOffset(mob.body.bones, mob.extents, rotations, GROUND_SMOOTHING);

/**
 * @param {Mob} mob
 * @param {Input} input
 * @returns {Pose}
 */
const walkFrame = (mob, input) => {
  const walk = role(mob, 'walk');
  const { root, rotations } = decodeFrame(sampleClip(walk, walkCursor(input.gaitPhase, walk.cycles)));
  return { root: [root[0], fit(mob, rotations), root[2]], rotations };
};

/**
 * @param {Mob} mob
 * @param {number} stanceWeight
 */
export const idleBase = (mob, stanceWeight) => {
  const { idle } = standing(mob);
  return blendPose(decodeFrame(idle.slack.base), decodeFrame(idle.aggravated.base), stanceWeight);
};

/**
 * @param {Mob} mob
 * @param {number} stanceWeight
 */
const stanceMotion = (mob, stanceWeight) => {
  const { idle } = standing(mob);
  return stanceWeight < 0.5 ? idle.slack.motion : idle.aggravated.motion;
};

/**
 * @param {Mob} mob
 * @param {Input} input
 * @param {number} stanceWeight
 */
const standingLocomotion = (mob, input, stanceWeight) => {
  const idlePose = applyMotion(
    idleBase(mob, stanceWeight),
    stanceMotion(mob, stanceWeight),
    input.idleTime ?? 0,
    input.id ?? input.seed,
  );
  if (input.speed <= 0) return idlePose;
  return walkToIdle(walkFrame(mob, input), idlePose, input.speed, role(mob, 'walk').idleBlendSpeed);
};

/**
 * The humanoid pose for one actor's game inputs: walk into idle, attack, head yaw, flinch.
 * @param {Mob} mob
 * @param {Input} input
 */
export const humanoidPose = (mob, input) => {
  const attack = role(mob, 'attack');
  const stanceWeight = input.stanceWeight ?? targetStanceWeight(input, mob);
  const walked = standingLocomotion(mob, input, stanceWeight);
  const attackTime = attackClipTime(input, attack);
  const attacked =
    attackTime === undefined ? walked : applyOverlay(mob.body, walked, attack, attackTime, 0, 'standing');
  const gazed = applyHeadYaw(mob.body, attacked, input.headYaw);
  return input.hitFlinchTime === undefined
    ? gazed
    : applyOverlay(mob.body, gazed, role(mob, 'flinch'), input.hitFlinchTime, flinchSideForId(input.id ?? 0), 'standing');
};

// ---- output shapes ----

/**
 * Per bone in body order: the rotation matrix, with an absent rotation as the identity.
 * @param {Mob} mob
 * @param {Pose} pose
 */
export const denseRotations = (mob, pose) => mob.body.bones.map((bone) => [...(pose.rotations[bone.id] ?? IDENTITY_M)]);

/**
 * Per bone in body order: r (9) then t (3), rest to posed.
 * @param {Mob} mob
 * @param {Pose} pose
 */
export const world = (mob, pose) => {
  const transforms = boneTransforms(mob.body.bones, pose);
  return mob.body.bones.map((bone) => {
    const { r, t } = transformOf(transforms, bone.id);
    return [...r, ...t];
  });
};

/**
 * @param {Mob} mob
 * @param {Pose} pose
 */
export const poseOutput = (mob, pose) => ({
  root: [...pose.root],
  rotations: denseRotations(mob, pose),
  world: world(mob, pose),
});
