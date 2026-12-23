// The pictures of the look study's drive (never merged): the study's car where the physics had it, tick by tick. A
// stage is `drive:<show>`, one of SHOWS. The drives are what `look_drive one <ground> <course> <m/s> 4` printed, as
// `<run>-<ground>.json` in the folder LOOK_DRIVE_RUNS. As ground.mjs, it writes the lab's asks beside the figures.
//
// A frame shows the car's body and its four wheels at the end of one tick of 1/30 s: where the body lay, how far each
// spring was pressed in, how each wheel was steered and how far it had turned. Nothing is smoothed but the camera.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { BONES, STATIC, facet, finish, pose, stance } from './modelling.mjs';
import { AXLES, car } from './vehicle.mjs';

const { LOOK_GROUND_TOOL: TOOL, LOOK_GROUND_FRAMES: FRAMES, LOOK_GROUND_TUNE: TUNE, LOOK_DRIVE_RUNS: RUNS } = process.env;
const PARTS = 'facets,tufts,torch-facing,shadow,sky,haze,bloom,tone,actor,warm-worn';
const SKY = 500;

/** The fields and shapes by the names of the drive's grounds, as the options that draw them. */
const GROUNDS = {
  facets: 'square', ramps: 'ramps', half: 'push=0.45 bumps=0.1666667', calm: 'push=0.3 bumps=0', mixed: 'mixed',
  'mixed-ramps': 'mixed ramps', 'calm-ramps': 'push=0.3 bumps=0 ramps',
};
const floors = (ground, places) => execFileSync(TOOL, ['floor', ...GROUNDS[ground].split(' ')], {
  input: places.map(([x, z]) => `${x} ${z} ${SKY}`).join('\n'), env: { ...process.env, MORK_LOOK_FIELD: 'scenes' }, maxBuffer: 1 << 26,
}).toString().trim().split('\n').map(Number);
const frames = (run, ground) => readFileSync(`${RUNS}/${run}-${ground}.json`, 'utf8').trim().split('\n').slice(0, -1).map((l) => JSON.parse(l));

// The springs' sag at rest, where the model's wheels sit: gravity by the square of the spring's own frequency (car.rs).
const SAG = [1.45, 1.45, 1.60, 1.60].map((hz) => 9.81 / (2 * Math.PI * hz) ** 2);
/** Where the car's parts of the shadow stand, ahead of its middle, and how high. */
const SHADES = [[0, 1.65], [1.30, 1.10], [-1.30, 1.65]];

const times = (a, b) => [0, 1, 2].map((r) => [0, 1, 2].map((c) => a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c]));
const by = (m, v) => m.map((row) => row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);
const turning = ([x, y, z, w]) => [
  [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
  [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
  [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
];
const about = { x: (a) => [[1, 0, 0], [0, Math.cos(a), -Math.sin(a)], [0, Math.sin(a), Math.cos(a)]], y: (a) => [[Math.cos(a), 0, Math.sin(a)], [0, 1, 0], [-Math.sin(a), 0, Math.cos(a)]] };

/** The bones' rows for a frame: the body on STATIC and the wheels on the first four. */
function posed(f) {
  const rows = Array.from({ length: BONES }, () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0]).flat();
  const put = (bone, m, t) => m.forEach((row, r) => rows.splice(bone * 12 + r * 4, 4, ...row, t[r]));
  const body = turning(f.rotation);
  put(STATIC, body, [0, 0, 0]);
  for (let i = 0; i < 4; i++) {
    const [x, y, z] = AXLES[i < 2 ? 'front' : 'rear'], hub = [i % 2 ? -x : x, y, z];
    const m = times(body, times(about.y(f.steer[i]), about.x(f.turned[i])));
    const at = by(body, [hub[0], hub[1] + f.strut[i] - SAG[i], hub[2]]), back = by(m, hub);
    put(i, m, at.map((c, r) => c - back[r]));
  }
  return rows;
}

const round = (values, i, wide) => { const of = values.slice(Math.max(0, i - wide), i + wide + 1); return of.reduce((a, b) => a + b, 0) / of.length; };

/** One camera for the three drives: beside the middle of the three cars at each tick, evened over a second. */
function beside(run, grounds, { turn, far, high, ahead = 0 }) {
  const all = grounds.map((g) => frames(run, g)), long = Math.max(...all.map((f) => f.length));
  const mid = [0, 1, 2].map((k) => Array.from({ length: long }, (_, i) => all.reduce((sum, f) => sum + (f[i] ?? f.at(-1)).at[k], 0) / all.length));
  const [xs, ys, zs] = mid.map((of) => of.map((_, i) => round(of, i, 15)));
  const way = Math.atan2(xs.at(-1) - xs[0], zs.at(-1) - zs[0]) + turn * Math.PI / 180;
  const eyes = xs.map((x, i) => [x + far * Math.sin(way), zs[i] + far * Math.cos(way)]);
  const under = grounds.map((g) => floors(g, eyes));
  const heights = eyes.map((_, i) => Math.max(ys[i] + high, ...under.map((u) => u[i] + 1.3)));
  const along = [Math.sin(way - turn * Math.PI / 180) * ahead, Math.cos(way - turn * Math.PI / 180) * ahead];
  return eyes.map((e, i) => [e[0], round(heights, i, 15), e[1], xs[i] + along[0], ys[i] + 0.75, zs[i] + along[1]]);
}

/** For a still: beside the car at each tick, by where its nose points, and never lower than a crouching eye. */
function standing(all, ground, { turn, far, high }) {
  const eyes = all.map(({ at, rotation }) => {
    const ahead = turning(rotation).map((row) => row[2]), way = Math.atan2(ahead[0], ahead[2]) + turn * Math.PI / 180;
    return [at[0] + far * Math.sin(way), at[2] + far * Math.cos(way)];
  });
  const under = floors(ground, eyes);
  return eyes.map((e, i) => [e[0], Math.max(all[i].at[1] + high, under[i] + 1.1), e[1], all[i].at[0], all[i].at[1] + 0.7, all[i].at[2]]);
}

const still = (run, ground, usual) => ({
  run, ground, camera: (all) => { const [turn, far, high] = (process.env.LOOK_DRIVE_CAM ?? usual).split(',').map(Number); return standing(all, ground, { turn, far, high }); },
});
const [turn, far, high] = (process.env.LOOK_DRIVE_CAM ?? '-74,6.0,1.6').split(',').map(Number), CAM = { turn, far, high };
const GENTLE = ['facets', 'mixed', 'mixed-ramps'];
const gentle = (ground) => ({ run: 'gentle', ground, camera: () => beside('gentle', GENTLE, CAM) });
const SHOWS = {
  'gentle-facets': gentle('facets'),
  'gentle-mixed': gentle('mixed'),
  'gentle-mixed-ramps': gentle('mixed-ramps'),
  // The other two fields to choose from, by the camera of the first three.
  'gentle-half': gentle('half'),
  'gentle-calm': gentle('calm'),
  // The steepest climb that `mixed` allows, and the hardest blow on today's facets.
  climb: still('climb', 'mixed', '90,7,1.2'),
  worst: still('worst', 'facets', '90,7,1.2'),
};

export function drive(name) {
  const [show, only] = name.split('@');
  const { run, ground, camera } = SHOWS[show];
  const all = frames(run, ground), eyes = camera(all);
  stance(pose('Idle_Loop', 0));
  const mesh = { ...car('plain', { wheels: [0, 1, 2, 3] }), height: 10 + SHADES[0][1] };
  // What stands for a shadow alone is a triangle of no size within the car.
  facet([[0, 0.8, 0], [0.001, 0.8, 0], [0, 0.8, 0.001]], STATIC, [0.1, 0.1, 0.1]);
  const speck = finish({ height: 0 });
  const wanted = only === undefined ? all.slice(0, 360).map((_, i) => i) : only.split(',').map(Number);
  const places = SHADES.map(([ahead]) => wanted.map((i) => {
    const off = by(turning(all[i].rotation), [0, 0, ahead]);
    return all[i].at.map((c, k) => c + off[k]);
  }));
  const under = floors(ground, places.flat().map(([x, , z]) => [x, z]));
  const show_ = places.flatMap((of, k) => of.map(([x, y, z], i) => {
    const lift = y - under[k * wanted.length + i];
    return k === 0 ? [mesh, stance(posed(all[wanted[i]])), x, z, 0, lift] : [{ ...speck, height: 10 + SHADES[k][1] }, 0, x, z, 0, lift];
  }));
  const out = process.argv[3], lines = [`parts ${PARTS}`, `figures ${out}`, `field ${GROUNDS[ground]}`, 'wait 700', `tune ${TUNE}`];
  for (let from = 0; from < wanted.length; from += 30) {
    const text = [...lines];
    wanted.slice(from, from + 30).forEach((i, k) => {
      text.push(`only ${from + k} ${show_.length} ${wanted.length}`, `shot ${FRAMES}/${show}/${String(i).padStart(3, '0')}.png ${eyes[Math.min(i, eyes.length - 1)].map((c) => c.toFixed(4)).join(' ')}`);
    });
    writeFileSync(`${out}.${String(from / 30).padStart(2, '0')}.ask`, `${text.join('\n')}\n`);
  }
  console.log(`${show}: ${all.length} ticks, ${wanted.length} pictures`);
  return { models: { car: mesh, speck }, show: show_ };
}
