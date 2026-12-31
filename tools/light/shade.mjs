// Works the shade of a picture out for itself and lays it over what the shaders drew (task/air-and-sun).
//
//   node tools/light/shade.mjs <view>.light <warm|halfway|cold|study> [figures]
//
// The dump is one of a check run under MORK_LIGHT=shade,<state>,proof: each pixel's shade with its raw sky level, and
// the way its surface looks. The rule and the values below are DESIGN.md's, written again and not taken from the
// client's; all they share is the picture. Figures are left out, and named with how many pixels they are, but with
// `figures`, for a run with that word: without it content's shares shade them and not this rule. Leaves with 1 where
// a channel is further off than half a packed step and what a screen can show.
import { readDump } from './read.mjs';

const FLOOR = 0.75 ** 2.2;
// What a figure's pixels are marked with: MORK_LIGHT_SAMPLE_ACTOR (capi/src/lights.rs).
const ACTOR = 2;

/** @typedef {[number, number, number]} Colour */
/** @typedef {{ sky: Colour, ground: Colour, high: Colour, low: Colour, nightSky: number, moon: number }} Look */
/** @type {{ warm: Look, cold: Look }} */
const LOOKS = {
  warm: {
    sky: [FLOOR, 0.684, 0.951],
    ground: [FLOOR, 0.539, 0.574],
    high: [0.95, 0.652, 0.402],
    low: [0.95, 0.5, 0.22],
    nightSky: 0.65,
    moon: 0.35,
  },
  cold: {
    sky: [0.763, 0.812, 0.87],
    ground: [FLOOR, 0.583, 0.656],
    high: [0.59, 0.646, 0.697],
    low: [0.59, 0.58, 0.56],
    nightSky: 0.75,
    moon: 0.25,
  },
};
/** The study's own light, a sun of one colour the whole day. */
const STUDY = {
  day: { sky: [0.3268, 0.4202, 0.5815], ground: [0.25, 0.254, 0.2702], beam: [1.75, 1.2146, 0.7548] },
  night: { sky: [1.3188, 1.3731, 1.4853], ground: [0.8404, 0.799, 0.7587], beam: [1.1168, 1.2299, 1.5] },
};

/** @param {number} value @param {number} from @param {number} to */
const share = (value, from, to) => Math.min(Math.max((value - from) / (to - from), 0), 1);
/** @param {number} a @param {number} b @param {number} t */
const mix = (a, b, t) => a * (1 - t) + b * t;

/** The sun's height over the horizon in degrees: straight from one stated hour to the next. @param {number} hour */
function sunHeight(hour) {
  if (hour < 5) return mix(-50, -10, hour / 5);
  if (hour < 7) return mix(-10, 15, (hour - 5) / 2);
  if (hour < 12.5) return mix(15, 50, (hour - 7) / 5.5);
  if (hour < 18) return mix(50, 15, (hour - 12.5) / 5.5);
  if (hour < 20.5) return mix(15, -10, (hour - 18) / 2.5);
  return mix(-10, -50, (hour - 20.5) / 3.5);
}

/** The light of an hour under one look, by channel. @param {Look} look @param {number} height */
function lightOf(look, height) {
  const [day, high] = [share(height, -5, 10), share(height, 10, 35)];
  return [0, 1, 2].map((c) => ({
    sky: mix(look.nightSky, look.sky[c] ?? 0, day),
    ground: mix(FLOOR, look.ground[c] ?? 0, day),
    beam: height > 0 ? mix(look.low[c] ?? 0, look.high[c] ?? 0, high) : look.moon,
  }));
}

/** @param {string} state @param {number} height */
function lightIn(state, height) {
  if (state === 'study') {
    const [day, { night, day: noon }] = [share(height, -5, 10), STUDY];
    return [0, 1, 2].map((c) => ({
      sky: mix(night.sky[c] ?? 0, noon.sky[c] ?? 0, day),
      ground: mix(night.ground[c] ?? 0, noon.ground[c] ?? 0, day),
      beam: (height > 0 ? noon : night).beam[c] ?? 0,
    }));
  }
  const [warm, cold] = [lightOf(LOOKS.warm, height), lightOf(LOOKS.cold, height)];
  const toCold = { warm: 0, halfway: 0.5, cold: 1 }[state];
  if (toCold === undefined) {
    throw new Error(`no state ${state}`);
  }
  return warm.map((w, c) => {
    const k = cold[c] ?? w;
    return { sky: mix(w.sky, k.sky, toCold), ground: mix(w.ground, k.ground, toCold), beam: mix(w.beam, k.beam, toCold) };
  });
}

const [path, state = 'warm', figures] = process.argv.slice(2);
if (path === undefined) {
  console.error('shade: a dump is needed');
  process.exit(2);
}
if (figures !== undefined && figures !== 'figures') {
  console.error(`shade: no word ${figures}`);
  process.exit(2);
}
const { width, height: rows, hour, maxLight, sides, light, part } = readDump(path);
const height = sunHeight(hour);
// Half a packed step at the darkest shade, and what a screen can show. The study's light goes down to a quarter, in
// steps of a forty-second.
const packed = state === 'study' ? (0.25 + 1 / 84) ** (1 / 2.2) - 0.25 ** (1 / 2.2) : 0.003;
const within = packed + 1 / 255;
const channels = lightIn(state, height);
const strength = share(Math.abs(height), 0, 5);
const [up, round] = [(height * Math.PI) / 180, ((162 + 15 * (hour - 12.5)) * Math.PI) / 180];
// The moon stands across from the sun, so either stands where the height is above the ground.
const over = height > 0 ? 1 : -1;
const toward = [Math.cos(up) * Math.cos(round), Math.sin(up), Math.cos(up) * Math.sin(round)].map((c) => c * over);

let [pixels, off, open, shut, sum, most, mostAt, leftOut] = [0, 0, 0, 0, 0, 0, 0, 0];
/** @type {Map<number, { pixels: number, off: number, most: number }>} */
const kinds = new Map();
for (let at = 0; at < light.length; at += 4) {
  if ((light[at] ?? 0) < 0) {
    continue;
  }
  const mark = (part[at + 3] ?? 0) % 1024;
  if (mark === ACTOR && figures === undefined) {
    leftOut++;
    continue;
  }
  const n = [part[at] ?? 0, part[at + 1] ?? 0, part[at + 2] ?? 0];
  const sun = strength * Math.max(n.reduce((dot, c, axis) => dot + c * (toward[axis] ?? 0), 0), 0);
  const inside = Math.max(
    n.reduce((all, c, axis) => all + c * c * (sides[2 * axis + (c > 0 ? 1 : 0)] ?? 0), 0),
    FLOOR,
  );
  const outside = share((light[at + 3] ?? 0) / maxLight, 0.5, 1);
  let apart = 0;
  channels.forEach(({ sky, ground, beam }, c) => {
    const under = mix(ground, sky, (1 + (n[1] ?? 0)) / 2) + beam * sun;
    const expected = mix(inside, under, outside);
    apart = Math.max(apart, Math.abs(expected ** (1 / 2.2) - (light[at + c] ?? 0) ** (1 / 2.2)));
  });
  pixels++;
  open += outside === 1 ? 1 : 0;
  shut += outside === 0 ? 1 : 0;
  sum += apart;
  off += apart > within ? 1 : 0;
  if (apart > most) {
    [most, mostAt] = [apart, at / 4];
  }
  const kind = kinds.get(mark) ?? { pixels: 0, off: 0, most: 0 };
  kinds.set(mark, {
    pixels: kind.pixels + 1,
    off: kind.off + (apart > within ? 1 : 0),
    most: Math.max(kind.most, apart),
  });
}
const where = `(${mostAt % width}, ${rows - 1 - Math.floor(mostAt / width)})`;
console.log(
  `${state} at ${hour.toFixed(2)}: ${pixels} pixels, ${open} open, ${shut} without sky; ${off} off by more than ` +
    `${within.toFixed(4)} on the screen, mean ${(sum / pixels).toFixed(5)}, most ${most.toFixed(4)} at ${where}`,
);
for (const [mark, kind] of [...kinds].sort(([a], [b]) => a - b)) {
  console.log(`  mark ${mark}: ${kind.pixels} pixels, ${kind.off} off, most ${kind.most.toFixed(4)}`);
}
if (leftOut > 0) {
  console.log(`  figures left out: ${leftOut} pixels, which without \`figures\` content's shares shade`);
}
process.exit(pixels > 0 && off === 0 ? 0 : 1);
