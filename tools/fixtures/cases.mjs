// The case lists. Inputs are fixed by a seeded generator, so a regeneration writes the same files.

/** @typedef {import('./reference.mjs').Mob} Mob */
/** @typedef {import('./reference.mjs').Input} Input */
/**
 * The mobs the cases are made for: the kinds the client draws, the synthetic mob made from one of them, and each
 * one prepared for composing.
 * @typedef {{ real: string[], synthetic: string, all: string[], byName: Record<string, Mob> }} Mobs
 */
/**
 * One layer-1 case, before the reference says what it expects.
 * @typedef {{ kind: 'clip', mob: string, clip: string, cursor: number }
 *   | { kind: 'motion', mob: string, stance: 'slack' | 'aggravated', time: number, seed: number }
 *   | { kind: 'overlay', mob: string, role: 'attack' | 'flinch', time: number, side: number }
 *   | { kind: 'ground', mob: string, cursor: number, smoothing: number }
 *   | { kind: 'walkToIdle', mob: string, cursor: number, speed: number, stanceWeight: number }
 *   | { kind: 'headYaw', mob: string, cursor: number, headYaw: number }
 *   | { kind: 'phase', seed: number, salt: number }
 *   | { kind: 'flinchSide', id: number }} LowCase
 */
/** @typedef {() => number} Random A generator of numbers in [0, 1). */

/**
 * The prepared mob `name`.
 * @param {Mobs} mobs
 * @param {string} name
 * @returns {Mob}
 */
export const mobNamed = (mobs, name) => {
  const mob = mobs.byName[name];
  if (!mob) throw new Error(`no mob ${name}`);
  return mob;
};

/**
 * mulberry32: a small seeded generator.
 * @param {number} seed
 * @returns {Random}
 */
export const rng = (seed) => {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
};

/**
 * @template Item
 * @param {Random} random
 * @param {Item[]} list
 * @returns {Item}
 */
const pick = (random, list) => /** @type {Item} */ (list[Math.floor(random() * list.length)]);

/**
 * @param {Random} random
 * @param {number} lo
 * @param {number} hi
 */
const between = (random, lo, hi) => lo + random() * (hi - lo);

/**
 * The walk cursors a looping clip is sampled at: on a key, between keys, the seam, past the end, negative.
 * @param {number} frames
 */
const loopCursors = (frames) => [
  0,
  1 / frames,
  0.5 / frames,
  (frames - 0.5) / frames,
  0.9999999,
  1,
  1.37,
  -0.25,
  -1,
  2.5,
];

/**
 * Cursors of a finite clip, in seconds over a span: the start, a key, between keys, the end, outside.
 * @param {number} span
 * @param {number} frames
 */
const finiteCursors = (span, frames) => [
  0,
  span / (frames - 1),
  span * 0.3333,
  span * 0.5,
  span,
  span * 1.5,
  -0.4,
];

/**
 * Layer 1: clip sampling, oscillators, ground fit, blends and overlays, each against one mob.
 * @param {Mobs} mobs
 * @param {Random} random
 * @returns {LowCase[]}
 */
export const lowLevelCases = (mobs, random = rng(1)) => {
  /** @type {LowCase[]} */
  const cases = [];
  for (const name of mobs.real) {
    const { roles } = mobNamed(mobs, name);
    const walk = roles.walk.clip;
    for (const cursor of loopCursors(walk.frames.length)) cases.push({ kind: 'clip', mob: name, clip: roles.walk.path, cursor });
    for (const stance of /** @type {const} */ (['slack', 'aggravated'])) {
      for (const time of [0, 0.7, 3.3, 25, 601.25]) {
        const seed = Math.floor(random() * 5000);
        cases.push({ kind: 'motion', mob: name, stance, time, seed });
      }
    }
    for (const role of /** @type {const} */ (['attack', 'flinch'])) {
      const { durationSimSeconds: span, frames } = roles[role].clip;
      const times = [0, span / (frames.length - 1), span * 0.17, span * 0.5, span * 0.93, span, span * 2, -0.1];
      for (const time of times) cases.push({ kind: 'overlay', mob: name, role, time, side: role === 'flinch' ? 0.37 : 0 });
    }
    for (const smoothing of [0, 0.006]) {
      for (const cursor of [0, 0.123, 0.5, 0.871]) cases.push({ kind: 'ground', mob: name, cursor, smoothing });
    }
    for (const speed of [0, 0.1, 0.3, 0.5]) {
      cases.push({ kind: 'walkToIdle', mob: name, cursor: between(random, 0, 1), speed, stanceWeight: pick(random, [0, 0.4, 1]) });
    }
  }
  const synth = mobs.synthetic;
  const { walk } = mobNamed(mobs, synth).roles;
  for (const cursor of loopCursors(walk.clip.frames.length)) cases.push({ kind: 'clip', mob: synth, clip: walk.path, cursor });
  const once = mobNamed(mobs, synth).clips.standing.walkOnce;
  if (!once) throw new Error(`the synthetic mob ${synth} has no finite walk`);
  for (const cursor of finiteCursors(once.durationSimSeconds, once.frames.length)) {
    cases.push({ kind: 'clip', mob: synth, clip: 'walkOnce', cursor });
  }
  for (const yaw of [0, 0.2, -0.7, 1.5, -3]) cases.push({ kind: 'headYaw', mob: synth, cursor: 0.31, headYaw: yaw });
  const [first] = mobs.real;
  if (first === undefined) throw new Error('no real mob');
  for (const yaw of [0.4, -1.2]) cases.push({ kind: 'headYaw', mob: first, cursor: 0.31, headYaw: yaw });
  /** @type {[number, number][]} */
  const phases = [[0, 0], [1, 2], [7, 1], [250, 3], [4093, 2], [123456, 1], [4294967295, 4], [987654321, 2]];
  for (const [seed, salt] of phases) {
    cases.push({ kind: 'phase', seed, salt });
  }
  for (const id of [0, 1, 2, 77, 4096, 123456789, 4294967295]) cases.push({ kind: 'flinchSide', id });
  return cases;
};

const SPEEDS = [0, 0, 0.05, 0.1, 0.3, 0.3, 0.8, 1, 2.2, 3];
const STANCE_WEIGHTS = [undefined, undefined, 0, 0.25, 0.49999, 0.5, 0.75, 1];
const YAWS = [0, 0, 0, 0.4, -0.4, 1.5, -2.9];

/**
 * Layer 2: one actor's game inputs per case. Fields left undefined are omitted, as the game omits them.
 * @param {Mobs} mobs
 * @param {{ real: number, synthetic: number }} perMob How many cases each real mob and the synthetic one get.
 */
export const orchestratedCases = (mobs, perMob) => {
  /** @type {{ mob: string, input: Input }[]} */
  const cases = [];
  mobs.all.forEach((name, index) => {
    const random = rng(100 + index);
    const mob = mobNamed(mobs, name);
    const [attack, flinch] = [mob.roles.attack.clip, mob.roles.flinch.clip];
    const count = name === mobs.synthetic ? perMob.synthetic : perMob.real;
    for (let n = 0; n < count; n++) {
      /** @type {Input} */
      const input = {
        id: random() < 0.85 ? Math.floor(random() * 4294967296) : undefined,
        seed: Math.floor(random() * 100000),
        gaitPhase: between(random, -4, 60),
        speed: pick(random, SPEEDS),
        chasing: random() < 0.3,
        idleTime: random() < 0.9 ? between(random, 0, 800) : undefined,
        stanceWeight: pick(random, STANCE_WEIGHTS),
        headYaw: pick(random, YAWS),
        attackWindup: 0,
        attackWindupSeconds: between(random, 0.2, 0.9),
      };
      const attackMode = random();
      if (attackMode < 0.35) {
        input.attackWindup = between(random, 0.001, input.attackWindupSeconds);
        if (random() < 0.3) input.attackWindup = input.attackWindupSeconds;
      } else if (attackMode < 0.55) {
        input.attackCooldown = between(random, 0.5, 2);
        input.attackWait = random() < 0.2 ? 0 : between(random, 0, input.attackCooldown);
      }
      if (random() < 0.4) input.hitFlinchTime = pick(random, [0, flinch.durationSimSeconds, between(random, 0, flinch.durationSimSeconds * 1.3)]);
      if (random() < 0.05) input.attackWindup = attack.durationSimSeconds;
      cases.push({ mob: name, input });
    }
  });
  return cases;
};
