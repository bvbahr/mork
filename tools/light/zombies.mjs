// Weighs how well a zombie stands out from what is behind it, by the trial's light and by the pin's (task/air-and-sun).
//
//   node tools/light/zombies.mjs <content root> <work folder> [<places>.json]
//
// The content root is a compiled one that holds the still views (scripts/content.sh); the sets made here go beside
// them, each a copy of a still view with zombies and cameras of its own, and the next compile takes them away.
//
// The places file, zombies-places.json where none is named, holds the cameras (`eye`, and `yaw` in degrees from +z to
// +x), each with the zombies that count in it and how far they are, and which cameras share a session: `day` is run at
// noon and in the evening, `dusk` as the sun sets, `night` with a flashlight in the hand of a player who stands at
// the first camera of each, `dark` at night with none. A view's zombies look to -z, at a camera that looks to +z, or
// by its `heading` in degrees. With `only`, a pattern, no other sessions are run than those whose names it fits:
// `warm+figures` is the warm light with the word `figures`, which shades figures as it does the world. A session
// shoots each camera twice, the second time without its actors.
//
// D is the mean over a zombie's pixels of |l with it - l without it|, in steps of 255, l the brightness of the encoded
// colour. Its pixels are those the check run marks as that figure's, whether they differ or not. A zombie of which no
// pixel is marked is hidden: it has no D, it is told by name, and the tool leaves with 1. So it does where a session
// gives no picture, where a beam falls on a zombie or on what is behind it in a view meant to be without, where a view
// meant to have the beam shows none of it, and where a zombie shows other pixels, or stands before something else, than
// in most sessions of the same cameras, as chunks were still to come. Such a session is shot again first. The client
// holds the figures still in runs like these.
//
// The tone is worked out from the pictures without it (curve.mjs), which is all the client does (tone.mjs).
//
// Four clients run at once. What is judged is kept in the work folder, and a run begun again goes on from there.
import { execFileSync, spawn } from 'node:child_process';
import { closeSync, cpSync, existsSync, mkdirSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { bright, toned } from './curve.mjs';
import { readDump, readPng } from './read.mjs';

/** @typedef {{ metres: number, x: number, z: number }} Zombie x and z in voxels */
/** @typedef {{ kind: 'wood' | 'wall', eye: number[], yaw: number, player: number[], heading?: number, zombies: Zombie[] }} View */
/** @typedef {{ views: Record<string, View>, sessions: { day: string[][], night: string[][], dark: string[][], dusk?: string[][] }, only?: string }} Places */
/** @typedef {{ name: string, set: string, light: string, palette: string, hour: string, lit: boolean, views: string[] }} Session */
/**
 * @typedef {object} Weighed
 * @property {string} view
 * @property {string} kind
 * @property {number} metres
 * @property {string} hour
 * @property {string} palette
 * @property {boolean} lit
 * @property {string} light
 * @property {number} pixels 0 for one that is hidden
 * @property {number[]} box of its pixels: left, top, right, bottom
 * @property {number} own its mean brightness, in steps of 255
 * @property {number} beamed how many of its pixels show a lamp's light, on it or behind it
 * @property {number} open how many of its pixels show the sky without it
 * @property {number} back how far what the others show then is from the eye, their mean in metres
 * @property {number} behind that of the same pixels without it
 * @property {number} d
 * @property {number | null} dToned null for the pin, which has no tone
 * @property {number | null} dNoDarker
 */

const CLIENTS = 4;
const TRIES = 3;
const [BASES, LIGHTS] = [
  { wood: 'still-wood', wall: 'still-street' },
  { pin: '', warm: 'warm', halfway: 'halfway', cold: 'cold', 'warm+figures': 'warm', 'halfway+figures': 'halfway', 'cold+figures': 'cold' },
];
/** The state of a light, whose name may end in a word that is on beside those of all. @param {string} light */
const stateOf = (light) => LIGHTS[/** @type {keyof typeof LIGHTS} */ (light)];
const WORDS = 'shade,sky,clouds,haze,dither';
// The landscape colours' trial's, for the blocks whose colour it changes.
/** @type {Record<string, number[]>} */
const DRY = { grass: [131, 131, 86], dirt: [106, 76, 54], stone: [140, 139, 135] };
// The figure is 1.48 m high: at a metre it would cover about so many pixels.
const WHOLE = 170_000;
// The level of light under the open sky at night, as a check run keeps it, is 0.0546: what is over it is a lamp's.
const MOON = 0.0549;
// How far a flashlight reaches, in metres.
const BEAM = 20;
// The ratio of D to the pin's under which a pair is marked for the owner (PLAN.md), by distance.
/** @type {Record<string, Record<string, number>>} */
const MARKS = {
  warm: { 4.8: 1, 12: 0.99, 24: 0.96, 48: 0.89, 96: 1.12 },
  halfway: { 4.8: 1, 12: 0.98, 24: 0.94, 48: 0.85, 96: 1.02 },
  cold: { 4.8: 1, 12: 0.97, 24: 0.91, 48: 0.8, 96: 0.88 },
};

const [contentPath, workPath, placesPath = join(import.meta.dirname, 'zombies-places.json')] = process.argv.slice(2);
if (!contentPath || !workPath) {
  console.error('zombies: a compiled content root and a work folder are needed');
  process.exit(2);
}
const [content, work] = [resolve(contentPath), resolve(workPath)];
/** @param {string} path */
const readJson = (path) => JSON.parse(readFileSync(path, 'utf8'));
/** @type {Places} */
const places = readJson(placesPath);
/** @param {string} name @returns {View} */
function viewOf(name) {
  const view = places.views[name];
  if (!view) throw new Error(`no view ${name}`);
  return view;
}

/** @param {string} path @param {(json: any) => void} change */
function edit(path, change) {
  const json = readJson(path);
  change(json);
  writeFileSync(path, JSON.stringify(json));
}

/** Writes the compiled set of one session.
 * @param {string} set @param {string} hour @param {string} palette @param {string[]} names */
function makeSet(set, hour, palette, names) {
  const first = viewOf(names[0] ?? '');
  const folder = join(content, set);
  rmSync(folder, { recursive: true, force: true });
  cpSync(join(content, `${BASES[first.kind]}-${hour}`), folder, { recursive: true });
  edit(join(folder, 'view.json'), ({ camera }) => {
    const { measure } = camera.viewpoints.at(-1);
    camera.travel_ms = 100;
    camera.check_settle_frames = 1200;
    camera.viewpoints = names.flatMap((name) => {
      const { eye, yaw } = viewOf(name);
      const [x = 0, y = 0, z = 0] = eye;
      const turned = (yaw * Math.PI) / 180;
      const target_m = [x + 200 * Math.sin(turned), y, z + 200 * Math.cos(turned)];
      // The chunks this camera brings into reach have the first hold to arrive in: a view is settled without them.
      return [name, `${name}-bare`].map((shot, i) => ({ name: shot, eye_m: eye, target_m, hold_ms: i ? 300 : 2000 }));
    });
    camera.viewpoints.at(-1).measure = measure;
  });
  // A join is most of a session on a loaded host: nothing here is timed, so the chunks come as fast as they can.
  edit(join(folder, 'client.json'), (json) => {
    json.worker_threads = 4;
    const { visit } = json;
    visit.timeout_ms = 600_000;
    visit.centre = first.eye.map((metres) => Math.floor(metres / 8));
  });
  const mobs = new Map(
    names.map(viewOf).flatMap(({ zombies, heading = 180 }) =>
      zombies.map(({ x, z }) => [`${x},${z}`, { x, z, heading_deg: heading }]),
    ),
  );
  edit(join(folder, 'server.json'), ({ players, world, capacity }) => {
    [players.spawn_x, players.spawn_z] = first.player.map((metres) => Math.round(2 * metres));
    world.mobs = Object.fromEntries(
      [...mobs.values()].map((at, i) => [
        `mork.light:z${i}`,
        { kind: 'mork.bestiary:zombie_1', ...at },
      ]),
    );
    Object.assign(world, { generation_threads: 4, chunk_loads_per_tick: 32, stream_kbit_per_s: 100_000 });
    world.interest.horizontal_m = 128;
    capacity.actors = 8 + mobs.size;
  });
  // They stand where they are put.
  edit(join(folder, 'actors.json'), ({ kinds }) => {
    const zombie = kinds['mork.bestiary:zombie_1'];
    zombie.sight.range_m = 0.1;
    zombie.hearing.range_scale = 0.01;
    [zombie.wander.pause_min_s, zombie.wander.pause_max_s] = [590, 600];
  });
  if (palette === 'dry') {
    edit(join(folder, 'blocks.json'), (json) => {
      const blocks = json.blocks ?? json;
      for (const [name, colour] of Object.entries(DRY)) blocks[`mork.natural-world:${name}`].colour = colour;
    });
  }
}

/** The processes under `pid`, with their names. @param {number} pid @returns {{ pid: number, name: string }[]} */
function under(pid) {
  const all = execFileSync('ps', ['-eo', 'pid=,ppid=,comm='], { encoding: 'utf8' })
    .trim()
    .split('\n')
    .map((line) => line.trim().split(/\s+/));
  /** @param {number} parent @returns {{ pid: number, name: string }[]} */
  const below = (parent) =>
    all
      .filter(([, ppid]) => Number(ppid) === parent)
      .flatMap(([child, , name = '']) => [{ pid: Number(child), name }, ...below(Number(child))]);
  return below(pid);
}

/** @param {number} ms */
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** What the client said of a view's check, or '' before it has. @param {string} folder @param {string} shot */
function saidOf(folder, shot) {
  const path = join(folder, 'still-light-client.log');
  const log = existsSync(path) ? readFileSync(path, 'utf8') : '';
  return log.split('\n').find((line) => line.startsWith(`check: viewpoint ${shot},`)) ?? '';
}

/** The last the harness said of a run that shot too little. @param {string} folder */
function whyNot(folder) {
  const said = readFileSync(join(folder, 'harness.log'), 'utf8').split('\n');
  const told = said.filter((line) => /FAIL|could not|never settled|gave an error|unusable|timed out/.test(line));
  return (told.length ? told : said.slice(-3)).join('; ');
}

/** Runs a session once; says whether it shot every picture and kept every dump. @param {Session} session @param {string} folder */
async function shoot(session, folder) {
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(join(folder, 'dump'), { recursive: true });
  const env = {
    ...process.env,
    MORK_CHECK_DUMP: join(folder, 'dump'),
    MORK_LIGHT: session.light === 'pin' ? '' : `${WORDS},${session.light.replace('+', ',')}`,
    MORK_LOOK_PLANTS: session.palette === 'dry' ? join(work, 'dry-plants.bin') : '',
    MORK_SOFTWARE_RENDER: '1',
    MORK_MEASURED_VIEW: 'reference-machine',
    MORK_RUN_DIR: folder,
  };
  const log = openSync(join(folder, 'harness.log'), 'w');
  const run = spawn('mise', ['run', 'harness', 'run', 'still-light', session.set], { env, stdio: ['ignore', log, log] });
  let over = false;
  const ended = new Promise((done) => run.on('close', () => done((over = true))));
  const shots = session.views.flatMap((name) => [name, `${name}-bare`]);
  const shot = () => shots.every((name) => existsSync(join(folder, 'still-light-viewpoints', `${name}.png`)));
  const start = Date.now();
  while (!over && !shot() && Date.now() - start < 900_000) await pause(500);
  // The last picture is written whole.
  await pause(500);
  // The measured window after the last shot is of no use here.
  for (const { pid, name } of run.pid && !over ? under(run.pid) : []) {
    if (name.startsWith('client-window')) process.kill(pid, 'SIGINT');
  }
  await ended;
  closeSync(log);
  return shot() && session.views.every((name) => existsSync(join(folder, 'dump', `${name}-bare.light`)));
}

/** @param {Session} session @param {string} folder @returns {{ zombies: Weighed[], faults: string[], unjudged: string[] }} */
function weigh(session, folder) {
  /** @type {Weighed[]} */
  const zombies = [];
  const faults = [];
  const unjudged = [];
  for (const [at, name] of session.views.entries()) {
    const view = viewOf(name);
    const lit = session.lit && at === 0;
    const dump = readDump(join(folder, 'dump', `${name}.light`));
    const empty = readDump(join(folder, 'dump', `${name}-bare.light`));
    const [shown, bare] = ['', '-bare'].map((end) => readPng(join(folder, 'still-light-viewpoints', `${name}${end}.png`)));
    if (!shown || !bare) throw new Error('two pictures');
    const beamed = Number(/ (\d+) beamed,/.exec(saidOf(folder, name))?.[1] ?? NaN);
    // A frame with a pixel out of the core's reach is not judged, but kept, and its beam not counted.
    if (Number.isNaN(beamed)) unjudged.push(`${session.name} ${name}`);
    if (lit && !(beamed > 0)) faults.push(`${session.name} ${name}: ${beamed} pixels in the beam`);
    // The pixels of each drawn figure, and where they are over the ground from the eye.
    /** @type {Map<number, { pixels: number[], x: number, z: number }>} */
    const figures = new Map();
    for (let y = 0; y < dump.height; y++) {
      for (let x = 0; x < dump.width; x++) {
        const from = 4 * ((dump.height - 1 - y) * dump.width + x);
        if ((dump.light[from] ?? 0) < 0 || ((dump.part[from + 2] ?? 0) & 1023) !== 2) continue;
        const row = dump.part[from] ?? 0;
        const figure = figures.get(row) ?? { pixels: [], x: 0, z: 0 };
        figures.set(row, figure);
        figure.pixels.push(y * dump.width + x);
        figure.x += dump.light[from + 1] ?? 0;
        figure.z += dump.light[from + 3] ?? 0;
      }
    }
    for (const { metres, x, z } of view.zombies) {
      const [east, north] = [(x + 0.5) / 2 - (view.eye[0] ?? 0), (z + 0.5) / 2 - (view.eye[2] ?? 0)];
      // What a trunk leaves of a figure may lie a metre from its middle.
      const near = [...figures.values()]
        .map(({ pixels, x: sumX, z: sumZ }) => ({
          pixels,
          off: Math.hypot(sumX / pixels.length - east, sumZ / pixels.length - north),
        }))
        .sort((a, b) => a.off - b.off)[0];
      const pixels = near && near.off < 1.5 ? near.pixels : [];
      const sums = { beamed: 0, open: 0, back: 0, own: 0, behind: 0, d: 0, toned: 0, noDarker: 0 };
      const box = [Infinity, Infinity, -Infinity, -Infinity];
      for (const pixel of pixels) {
        const [with_, without] = [shown, bare].map((picture) =>
          [0, 1, 2].map((c) => (picture.pixels[pixel * picture.channels + c] ?? 0) / 255),
        );
        if (!with_ || !without) continue;
        const from = 4 * ((dump.height - 1 - Math.floor(pixel / dump.width)) * dump.width + (pixel % dump.width));
        const [seen = 0, ...to] = empty.light.subarray(from, from + 4);
        if (session.hour === 'night' && Math.max(seen, dump.light[from] ?? 0) > MOON) sums.beamed++;
        if (seen < 0) sums.open++;
        else sums.back += Math.hypot(...to);
        sums.own += 255 * bright(with_);
        sums.behind += 255 * bright(without);
        sums.d += 255 * Math.abs(bright(with_) - bright(without));
        if (session.light !== 'pin') {
          for (const [key, noDarker] of /** @type {const} */ ([['toned', false], ['noDarker', true]])) {
            const [a = 0, b = 0] = [with_, without].map((colour) =>
              bright(toned(colour, stateOf(session.light), noDarker).map((value) => Math.round(255 * value))),
            );
            sums[key] += Math.abs(a - b);
          }
        }
        const [px, py] = [pixel % dump.width, Math.floor(pixel / dump.width)];
        box[0] = Math.min(box[0] ?? 0, px);
        box[1] = Math.min(box[1] ?? 0, py);
        box[2] = Math.max(box[2] ?? 0, px);
        box[3] = Math.max(box[3] ?? 0, py);
      }
      /** @param {number} sum */
      const mean = (sum) => sum / pixels.length;
      if (!lit && sums.beamed > 0) faults.push(`${session.name} ${name} ${metres} m: ${sums.beamed} pixels in the beam`);
      zombies.push({
        view: name,
        kind: view.kind,
        metres,
        hour: session.hour,
        palette: session.palette,
        lit,
        light: session.light,
        pixels: pixels.length,
        box,
        beamed: sums.beamed,
        open: sums.open,
        back: sums.back / Math.max(pixels.length - sums.open, 1),
        own: mean(sums.own),
        behind: mean(sums.behind),
        d: mean(sums.d),
        dToned: session.light === 'pin' ? null : mean(sums.toned),
        dNoDarker: session.light === 'pin' ? null : mean(sums.noDarker),
      });
    }
  }
  return { zombies, faults, unjudged };
}

mkdirSync(work, { recursive: true });
execFileSync('node', [join(import.meta.dirname, '../plants/gen.mjs'), join(work, 'dry-plants.bin')], {
  env: { ...process.env, MORK_PLANTS_PALETTE: 'tuned' },
  stdio: 'ignore',
});
/** @type {Session[]} */
const sessions = [];
const { day, night, dark, dusk = [] } = places.sessions;
for (const [group, hour, lit] of /** @type {[string[][], string, boolean][]} */ ([
  [night, 'lit', true],
  [dark, 'night', false],
  [dusk, 'dusk', false],
  [day, 'evening', false],
  [day, 'noon', false],
])) {
  for (const [i, views] of group.entries()) {
    for (const palette of ['today', 'dry']) {
      const set = `zz-z-${hour}-${palette}-${i}`;
      const lights = Object.keys(LIGHTS).filter((light) => new RegExp(places.only ?? '').test(`${set}-${light}`));
      if (lights.length > 0) makeSet(set, hour, palette, views);
      for (const light of lights) {
        sessions.push({ name: `${set}-${light}`, set, light, palette, hour: lit ? 'night' : hour, lit, views });
      }
    }
  }
}
console.log(`${sessions.length} sessions, ${sessions.reduce((sum, { views }) => sum + 2 * views.length, 0)} pictures`);

/** Shoots and weighs these, some at once. @param {Session[]} waiting */
async function weighAll(waiting) {
  let left = waiting.length;
  await Promise.all(
    Array.from({ length: CLIENTS }, async () => {
      for (let session = waiting.shift(); session; session = waiting.shift()) {
        const folder = join(work, session.name);
        const start = Date.now();
        let tries = 1;
        while (!(await shoot(session, folder)) && tries < TRIES) {
          console.log(`${session.name} once more after ${((Date.now() - start) / 1000).toFixed(0)} s: ${whyNot(folder)}`);
          tries++;
        }
        const whole = session.views.every((name) => existsSync(join(folder, 'dump', `${name}-bare.light`)));
        if (whole) writeFileSync(join(folder, 'weighed.json'), JSON.stringify(weigh(session, folder)));
        // Thirty megabytes a view.
        if (whole) rmSync(join(folder, 'dump'), { recursive: true, force: true });
        const seconds = ((Date.now() - start) / 1000).toFixed(0);
        console.log(`${session.name} ${whole ? 'weighed' : 'FAILED'}, ${tries} tries, ${seconds} s; ${--left} left`);
      }
    }),
  );
}

const isWeighed = (/** @type {Session} */ { name }) => existsSync(join(work, name, 'weighed.json'));
/** The sessions in which a zombie or what is behind it is not as in most sessions of the same cameras, and where. */
function oddOnes() {
  /** @type {Map<string, Map<string, { session: Session, view: string }[]>>} */
  const seen = new Map();
  for (const session of sessions.filter(isWeighed)) {
    /** @type {{ zombies: Weighed[] }} */
    const { zombies } = readJson(join(work, session.name, 'weighed.json'));
    for (const [i, { view, pixels, open, back }] of zombies.entries()) {
      const key = `${session.lit} ${session.views.join()} ${i}`;
      const ways = seen.get(key) ?? new Map();
      seen.set(key, ways);
      const way = `${pixels} ${open} ${back.toFixed(1)}`;
      ways.set(way, [...(ways.get(way) ?? []), { session, view }]);
    }
  }
  /** @type {Map<Session, Set<string>>} */
  const odd = new Map();
  for (const ways of seen.values()) {
    const [, ...others] = [...ways.values()].sort((a, b) => b.length - a.length);
    for (const { session, view } of others.flat()) odd.set(session, (odd.get(session) ?? new Set()).add(view));
  }
  return [...odd].map(([session, views]) => ({ session, views: [...views] }));
}

await weighAll(sessions.filter((session) => !isWeighed(session)));
for (let round = 1, odd = oddOnes(); odd.length && round < TRIES; round++, odd = oddOnes()) {
  console.log(`${odd.length} sessions show a zombie otherwise than most do, and are shot again`);
  await weighAll(odd.map(({ session }) => session));
}
/** @type {string[]} */
const faults = oddOnes().map(({ session, views }) => `${session.name}: a zombie not as in most sessions in ${views.join(', ')}`);
let unjudged = 0;

/** @type {Weighed[]} */
const all = [];
for (const { name } of sessions) {
  const path = join(work, name, 'weighed.json');
  if (!existsSync(path)) {
    faults.push(`${name}: no picture`);
    continue;
  }
  const one = readJson(path);
  all.push(...one.zombies);
  faults.push(...one.faults);
  unjudged += (one.unjudged ?? []).length;
}
// Two zombies of a view may stand equally far: it is their place in the picture that tells them apart.
/** @param {Weighed} one */
const keyOf = ({ view, metres, hour, palette, lit, box }) => [view, metres, hour, palette, lit, box].join(' ');
const pins = new Map(all.filter(({ light }) => light === 'pin').map((one) => [keyOf(one), one]));
/** @typedef {Weighed & { pin: number, pinOwn: number, pinBehind: number, mark: number, plain: number, tone: number, noDarker: number, shown: number }} Row */
/** @type {Row[]} */
const rows = [];
for (const one of all) {
  const about = `${one.view} ${one.metres} m ${one.hour}${one.lit ? ' lit' : ''} ${one.palette} ${one.light}`;
  if (one.pixels === 0) {
    faults.push(`${about}: HIDDEN`);
    continue;
  }
  const pin = pins.get(keyOf(one));
  // Beyond the beam a pair is one of the night's without it, which another session weighs.
  if (one.lit && one.metres > BEAM) continue;
  if (one.light === 'pin' || !pin || pin.pixels === 0) continue;
  const mark = MARKS[stateOf(one.light)]?.[one.metres] ?? 1;
  // Worst first is by how far under its mark a pair is with the tone, which is how the light is offered.
  const [plain = 0, tone = 0, noDarker = 0] = [one.d, one.dToned ?? 0, one.dNoDarker ?? 0].map((d) => d / (pin.d * mark));
  const shown = one.pixels * one.metres ** 2 / WHOLE;
  rows.push({ ...one, pin: pin.d, pinOwn: pin.own, pinBehind: pin.behind, mark, plain, tone, noDarker, shown });
}
rows.sort((a, b) => a.tone - b.tone);
const columns = ['view', 'kind', 'metres', 'hour', 'lit', 'palette', 'light', 'pixels', 'shown', 'pin', 'd', 'dToned', 'dNoDarker', 'mark', 'plain', 'tone', 'noDarker', 'own', 'behind', 'pinOwn', 'pinBehind'];
const cell = (/** @type {unknown} */ value) => (typeof value === 'number' ? String(Math.round(value * 1000) / 1000) : String(value));
writeFileSync(
  join(work, 'zombies.csv'),
  [columns.join(','), ...rows.map((row) => columns.map((column) => cell(row[/** @type {keyof Row} */ (column)])).join(','))].join('\n') + '\n',
);
writeFileSync(join(work, 'rows.json'), JSON.stringify(rows));
for (const fault of faults) console.log(fault);
/** @param {'plain' | 'tone' | 'noDarker'} of */
const under1 = (of) => rows.filter((row) => row[of] < 1).length;
console.log(`${rows.length} pairs; under their mark ${under1('plain')} without tone, ${under1('tone')} with it, ${under1('noDarker')} with no-darker; ${unjudged} pictures the core did not judge; ${faults.length} faults`);
process.exit(faults.length === 0 ? 0 : 1);
