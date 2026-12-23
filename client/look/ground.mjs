// The scenes of the look study's ground trial (never merged): who stands where on the field's ground, and the places
// each scene is photographed from. A stage is `ground:<scene>`, or `ground:<scene>-rough` for rough-hewn cuts. Beside
// the figures' file it writes the lab's ask for the scene's pictures (`<out.bin>.ask`), named in the folder
// LOOK_GROUND_FRAMES. LOOK_GROUND_TOOL is the built example `look_ground` of the core: it says where the drawn ground
// lies, so that each foot is set down on it.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { P, bone, pose, poses, stance } from './modelling.mjs';
import { survivorFacet } from './people.mjs';
import * as clothes from './gear.mjs';

const TOOL = process.env.LOOK_GROUND_TOOL, FRAMES = process.env.LOOK_GROUND_FRAMES, TUNE = process.env.LOOK_GROUND_TUNE;
const PARTS = 'facets,tufts,torch-facing,shadow,sky,haze,bloom,tone,actor,trees,warm-worn';
const SKY = 500;

const tool = (words, input) => execFileSync(TOOL, words, { input, env: { ...process.env, MORK_LOOK_FIELD: 'scenes' }, maxBuffer: 1 << 26 }).toString().trim().split('\n');
/** The drawn floor's height at each [x, z, from]. */
const floors = (options, places) => tool(['floor', ...options.split(' ')], places.map((p) => p.join(' ')).join('\n')).map(Number);

/** Where the pose has a joint, in the figure's own metres. */
function joint(rows, name) {
  const at = rows.slice(bone[name] * 12, bone[name] * 12 + 12), p = P(name);
  return [0, 1, 2].map((r) => at[r * 4] * p[0] + at[r * 4 + 1] * p[1] + at[r * 4 + 2] * p[2] + at[r * 4 + 3]);
}
const degrees = 180 / Math.PI;
const world = ({ x, z, yaw }, [fx, , fz]) => {
  const c = Math.cos(yaw / degrees), s = Math.sin(yaw / degrees);
  return [x + c * fx + s * fz, z - s * fx + c * fz];
};

/** Bends the legs of everybody so that each foot is set on the ground under it, and gives how much each one is
    lifted from the ground under their middle. */
function settle(people, options) {
  const asked = [];
  for (const p of people) {
    p.rows = pose(p.clip, p.at, p.bends);
    p.feet = ['l', 'r'].map((s) => ['thigh', 'calf', 'foot', 'ball'].map((b) => joint(p.rows, `${b}_${s}`)));
    const from = p.from ?? SKY;
    asked.push([p.x, p.z, from], ...p.feet.flatMap(([, , ankle, ball]) => [ankle, ball].map((j) => [...world(p, j), from])));
  }
  const found = floors(options, asked);
  people.forEach((p, i) => {
    const [middle, ...under] = found.slice(i * 5, i * 5 + 5);
    const ground = [0, 1].map((k) => {
      const [heel, toe] = under.slice(k * 2, k * 2 + 2);
      const [, , ankle, ball] = p.feet[k];
      // A foot over an edge stands on the higher side of it, level.
      return Math.abs(toe - heel) > 0.2 ? { up: Math.max(heel, toe) - middle, tip: 0 }
        : { up: heel - middle, tip: -Math.atan2(toe - heel, Math.hypot(ball[0] - ankle[0], ball[2] - ankle[2])) };
    });
    p.lift = Math.min(ground[0].up, ground[1].up);
    const bends = { ...p.bends };
    ['l', 'r'].forEach((s, k) => {
      const [hip, knee, ankle] = p.feet[k].map(([, y, z]) => [y, z]);
      const { up, tip } = ground[k];
      const to = [ankle[0] + up - p.lift, ankle[1]];
      const angle = (a, b) => { const f = Math.atan2(b[1] - a[1], b[0] - a[0]); return f < 0 ? f + 2 * Math.PI : f; };
      const long = (a, b) => Math.hypot(b[0] - a[0], b[1] - a[1]);
      const upper = long(hip, knee), lower = long(knee, ankle);
      const reach = Math.min(Math.max(long(hip, to), Math.abs(upper - lower) + 0.02), upper + lower - 1e-4);
      const wide = Math.acos((upper * upper + reach * reach - lower * lower) / (2 * upper * reach));
      const thigh = angle(hip, to) - wide;
      const bent = [hip[0] + upper * Math.cos(thigh), hip[1] + upper * Math.sin(thigh)];
      const byThigh = thigh - angle(hip, knee), all = angle(bent, to) - angle(knee, ankle);
      bends[`thigh_${s}`] = [byThigh * degrees, 0, 0];
      bends[`calf_${s}`] = [(all - byThigh) * degrees, 0, 0];
      bends[`foot_${s}`] = [(tip - all) * degrees, 0, 0];
    });
    p.rows = pose(p.clip, p.at, bends);
  });
}

const idle = (build, x, z, yaw, more = {}) => ({ build, clip: 'Idle_Loop', at: 0.3, bends: {}, x, z, yaw, ...more });
const walking = (build, x, z, yaw, at, more = {}) => ({ build, clip: 'Walk_Loop', at, bends: {}, x, z, yaw, ...more });
const torch = (x, z, yaw, more = {}) => ({ build: 'torch', clip: 'Idle_Torch_Loop', at: 0.4, bends: {}, x, z, yaw, ...more });
const { scavenger, farmHand, utilityWorker, soldier, traveller } = clothes;

/** The scenes: `people`, whether `trees` stand about, and `shots` as [name, eye x, height, z, target x, height, z,
    degrees]: a height as text is over the ground there. The torch is the first one's, if they bear it. */
const EYE = '+1.65';
export const SCENES = {
  hill: () => ({
    trees: true,
    people: [idle(scavenger, 49.4, 195.6, -150), idle(farmHand, 51.6, 192.2, 60), walking(traveller, 55.2, 189.4, 140, 0.25), idle(utilityWorker, 59.6, 193.4, -60), idle(soldier, 63.5, 183.5, 160)],
    shots: [
      ['hill-near', 44, EYE, 200, 60, '+0.6', 186],
      ['hill-feet', 46.4, '+1.1', 197.4, 50.4, '+0.35', 194.4],
      ['hill-far', 23.5, EYE, 221, 58, '+1', 186],
      ['hill-across', 62, EYE, 205, 50, '+0.5', 189],
    ],
  }),
  pit: () => ({
    trees: true,
    people: [idle(farmHand, 49.4, 187.1, 40, { from: -11 }), idle(scavenger, 47.4, 189.2, 130)],
    shots: [['pit', 53.2, EYE, 190.6, 48.9, -10.6, 187], ['pit-over', 47.2, '+1.75', 184.4, 49.4, -11.2, 187.4]],
  }),
  steps: () => ({
    trees: true,
    people: [walking(traveller, 38.75, 197.75, 0, 0.3), idle(utilityWorker, 40.8, 193.4, 200)],
    shots: [['steps', 43.2, EYE, 191.4, 38.6, -6.4, 198.4], ['steps-near', 41.4, EYE, 196.4, 38.6, -7.0, 197.6]],
  }),
  tunnel: () => ({
    trees: true,
    people: [torch(61.9, 189.6, 176, { from: -11.5 }), idle(soldier, 60.4, 180.9, 160)],
    shots: [
      ['tunnel-out', 64.6, EYE, 175.6, 61.4, -11.2, 184],
      ['tunnel-in', 61.5, -10.95, 184.4, 61.9, -11.5, 194],
      ['tunnel-mouth', 61.9, -10.9, 193.6, 61.7, -11.4, 183],
    ],
  }),
  build: () => ({
    trees: true,
    people: [idle(farmHand, 54.6, 209.4, 200), idle(scavenger, 69.4, 202.6, 60), idle(soldier, 71.6, 206.0, 100), idle(traveller, 73.6, 211.6, -30)],
    shots: [
      ['wall-below', 50.8, EYE, 205.6, 56.4, -3.9, 211],
      ['wall-above', 61.4, EYE, 215.6, 55.6, -4.6, 211],
      ['floor-above', 62.6, EYE, 197.6, 69.8, -3.2, 203],
      ['floor-below', 76.2, EYE, 207.6, 69.2, -4.6, 202.4],
      ['upright', 77.4, EYE, 210.4, 71.4, -8.9, 213.8],
    ],
  }),
  cave: () => ({
    trees: true,
    people: [torch(33.6, 206.4, 170, { from: -8 }), idle(traveller, 34.8, 193.6, 200)],
    shots: [
      ['cave-mouth', 37.4, EYE, 187.4, 33.2, -7.4, 199],
      ['cave-inside', 34.2, -8.2, 211, 33, -8.4, 197],
      ['overhang', 82.4, EYE, 217.6, 73.4, -12, 222],
    ],
  }),
  corners: () => ({
    people: [idle(scavenger, 80.05, 173.6, 10), idle(farmHand, 92.6, 178.2, -160)],
    shots: [
      ['corner-tops', 80, EYE, 180.2, 80, -5.0, 174.6],
      ['corner-above', 77.75, -4.0, 177.4, 77.75, -4.9, 174.75, 40],
      ['corner-below', 82.25, -4.0, 177.4, 82.25, -5.1, 174.75, 40],
      ['corner-skin', 94.2, EYE, 180.4, 90.75, -7.7, 176.75, 45],
    ],
  }),
  walkable: () => ({
    people: [idle(scavenger, 49.4, 195.6, -150), idle(farmHand, 51.6, 192.2, 60), idle(soldier, 63.5, 183.5, 160)],
    shots: [40, 50, 60].map((limit) => ({ tune: `walk=${limit}`, shots: [[`walkable-${limit}`, 23.5, EYE, 221, 58, '+1', 186], [`walkable-${limit}-near`, 44, EYE, 200, 60, '+0.6', 186]] })).flat(),
  }),
};

/** The walk: a figure for each frame, from the tool's path. */
const WALK = { from: [52, 208.25], step: 0.14, frames: 236, limit: 50 };
function walk() {
  const path = tool(['walk', ...WALK.from, 1, 0, WALK.step, WALK.frames, WALK.limit].map(String))
    .map((line) => { const [x, y, z, , state] = line.split(' '); return { x: +x, y: +y, z: +z, state }; });
  const last = path.findIndex((p) => p.state !== 'walks');
  // One turn of the clip carries the feet twice as far as one foot goes from front to back.
  const turn = clipLength('Walk_Loop');
  const along = Array.from({ length: 32 }, (_, i) => joint(pose('Walk_Loop', turn * i / 32), 'foot_l')[2]);
  const stride = 2 * (Math.max(...along) - Math.min(...along));
  console.log(`the walk: stopped at frame ${last}, ${path.at(-1).state}, a stride of ${stride.toFixed(2)} m`);
  const people = path.map(({ x, y, z, state }, i) => (state === 'walks'
    ? walking(traveller, x, z, 90, (i * WALK.step / stride % 1) * turn, { from: y + 0.7 })
    : idle(traveller, x - 0.12, z, 90, { from: y + 0.3 })));
  const eased = (i, k) => { let sum = 0, n = 0; for (let j = Math.max(0, i - 9); j <= Math.min(path.length - 1, i + 9); j++) { sum += path[j][k]; n++; } return sum / n; };
  const frames = path.slice(0, last + 14).map((_, i) => {
    const [x, y, z] = ['x', 'y', 'z'].map((k) => eased(i, k));
    return { only: [i, 1000], shots: [[`walk/${String(i).padStart(3, '0')}`, x - 1.6, y + 1.9, z - 5.2, x + 0.8, y + 0.8, z]] };
  });
  const row = [{ only: [6, 30], shots: [['walk-row', 56, EYE, 197.5, 63.5, '+0.6', 208.25], ['walk-row-down', 85, '+2.2', 199, 74, -8.5, 208.25]] }];
  return { people, shots: [...frames, ...row], one: true };
}
const clipLength = (clip) => (clipLength[clip] ??= (() => {
  const file = readFileSync(process.argv[2]), long = file.readUInt32LE(12), g = JSON.parse(file.subarray(20, 20 + long).toString());
  return Math.max(...g.animations.find((a) => a.name === clip).samplers.map((s) => g.accessors[s.input].max[0]));
})());

/** The pines, rocks and things of the study's own hill, but for those where somebody digs or builds now. */
function dressing({ models: m, stages: { day } }) {
  const people = [m.survivor, m.zombie, m.runner];
  const busy = [[49.2, 187, 5], [38.8, 198, 6], [61.8, 184, 7], [51.4, 193, 3.2]];
  return day.filter(([mesh, , x, z]) => !people.includes(mesh) && busy.every(([bx, bz, by]) => Math.hypot(x - bx, z - bz) > by));
}

export function ground(name, figures) {
  const [scene, cut] = name.split('-');
  const options = cut === 'rough' ? 'rough' : 'square';
  const { people, shots, trees, one } = scene === 'walk' ? walk() : SCENES[scene]();
  stance(pose('Idle_Loop', 0));
  settle(people, options);
  const made = new Map();
  const mesh = (p) => {
    const make = () => (p.build === 'torch' ? survivorFacet([p.rows], { torch: true }) : p.build([p.rows], { torch: false }));
    if (one && !made.has(p.build)) made.set(p.build, make());
    return one ? made.get(p.build) : make();
  };
  const show = people.map((p) => [mesh(p), stance(p.rows), p.x, p.z, p.yaw, p.lift, p.from]);
  const all = trees ? figures() : undefined;
  if (all !== undefined) {
    // The study's own things stand by the poses that `figures` has just added.
    const rest = 0;
    show.push(...dressing(all).map(([m, , ...place]) => [m, rest, ...place]));
  }
  const out = process.argv[3], end = cut === 'rough' ? '-rough' : '';
  const lines = [`parts ${PARTS}`, `figures ${out}`, `field ${options}`, 'wait 700'];
  const asks = (Array.isArray(shots[0]) ? [{ shots }] : shots).flatMap(({ shots: of, only, tune }) => of.map((shot) => ({ shot, only, tune: tune ?? '' })));
  // The lab takes 32 shots an ask, and one tune.
  const parts = [];
  for (const a of asks) {
    if (parts.length === 0 || parts.at(-1).length === 30 || parts.at(-1)[0].tune !== a.tune) parts.push([]);
    parts.at(-1).push(a);
  }
  parts.forEach((part, i) => {
    const text = [...lines, `tune ${TUNE}${part[0].tune === '' ? '' : `,${part[0].tune}`}`];
    for (const { shot: [shot, ...place], only } of part) {
      text.push(`only ${only === undefined ? '0 0 0' : `${only[0]} ${people.length} ${only[1]}`}`, `shot ${FRAMES}/${shot}${end}.png ${place.join(' ')}`);
    }
    writeFileSync(`${out}.${i}.ask`, `${text.join('\n')}\n`);
  });
  return { models: Object.fromEntries(show.map(([m], i) => [i, m])), show };
}
