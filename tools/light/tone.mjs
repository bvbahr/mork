// Works the trial's tone out for itself, and holds what the client drew to it (task/air-and-sun).
//
//   node tools/light/tone.mjs <plain>.png <shown>.png <words> [apart]
//
// Two pictures of one still view: of a run without the words, and of one with them on top. <words> are MORK_LIGHT's of
// the second that matter here: `tone`, `no-darker`, `dither` and the state, warm where none is named. Each channel is
// held to what the curve makes of the first picture's, to the nearest step of 255; under the dither it may be a step
// further off, but where the curve leaves black it is black, and nowhere else. Then what the tone took and gave.
//
// The sun moves between two runs, and [apart] is how far the pictures of two like runs may lie from each other for that,
// in steps: 0 where it is not said, which holds of the words alone, without the sun's shade and sky, beside none.
//
// EXPONENT and LEVELS are the light curve's where they are not the shipped ones. The rule and the values are PLAN.md's
// and DESIGN.md's, and not taken from the client's. Leaves with 1 where a pixel is off.
import { readPng } from './read.mjs';

/** @type {Record<string, { contrast: number, saturation: number, tint: number[] }>} */
const TONES = {
  warm: { contrast: 0.4, saturation: 0.8, tint: [255, 250, 242] },
  halfway: { contrast: 0.4, saturation: 0.76, tint: [249.5, 250, 248.5] },
  cold: { contrast: 0.4, saturation: 0.72, tint: [244, 250, 255] },
  study: { contrast: 0.45, saturation: 0.8, tint: [255, 250, 242] },
};
const EXPONENT = Number(process.env['EXPONENT'] ?? 2.2);
const LEVELS = Number(process.env['LEVELS'] ?? 15);
// Moonlit white, and never lower than as shipped.
const START = Math.max(0.267, (4 / LEVELS) ** (EXPONENT / 2.2));
// Of a step of 255, for the arithmetic of the GPU: a value this near the middle of two may be rounded either way.
const NEAR = 0.02;

const [plainPath, shownPath, words = '', apart = '0'] = process.argv.slice(2);
const between = Number(apart);
const said = words.split(',').filter((word) => word !== '');
const toned = said.includes('tone');
const noDarker = said.includes('no-darker');
const dither = said.includes('dither');
const states = said.filter((word) => word in TONES);
const tone = TONES[states[0] ?? 'warm'];
const known = said.every((word) => word in TONES || ['tone', 'no-darker', 'dither'].includes(word));
if (!plainPath || !shownPath || !tone || !known || states.length > 1 || !(toned || dither)) {
  console.error('tone: a picture without, one with, and the words tone[,no-darker][,dither][,<state>] are needed');
  process.exit(2);
}
const [plain, shown] = [readPng(plainPath), readPng(shownPath)];
if (plain.width !== shown.width || plain.height !== shown.height || plain.channels !== shown.channels) {
  console.error('tone: the pictures are of two sizes');
  process.exit(2);
}

/** @param {number[]} c of 1 */
const bright = ([r = 0, g = 0, b = 0]) => 0.2126 * r + 0.7152 * g + 0.0722 * b;
/** @param {number[]} c of 1 @returns {number[]} */
function curve(c) {
  if (!toned || !tone) return c;
  const l = bright(c);
  const up = Math.min(Math.max((l - START) / 0.18, 0), 1);
  const w = up * up * (3 - 2 * up);
  const k = 1 + tone.contrast * (l * (3 - 2 * l) - 1);
  return c.map((value, i) => {
    const s = (l + (value - l) * tone.saturation) * k * (((tone.tint[i] ?? 0) * 1.02) / 255);
    const out = Math.min(Math.max(value + (s - value) * w, 0), 1);
    return noDarker ? Math.max(out, value) : out;
  });
}

/** How far the curve carries a difference of so many steps on each channel of `own`, of which it makes `right`.
 * @param {number[]} own @param {number[]} right @returns {number[]} in steps */
function carriedBy(own, right) {
  const carried = [0, 0, 0];
  for (const moved of own.keys()) {
    const [up, down] = [between, -between].map((steps) =>
      curve(own.map((value, c) => (c === moved ? value + steps / 255 : value))),
    );
    for (const [c, value] of right.entries()) {
      const most = Math.max(Math.abs((up?.[c] ?? 0) - value), Math.abs((down?.[c] ?? 0) - value));
      carried[c] = (carried[c] ?? 0) + 255 * most;
    }
  }
  return carried;
}

const pixels = plain.width * plain.height;
let [off, most, mostAt, under, moved, dithered, blacked, least, lost, gained] = [0, 0, 0, 0, 0, 0, 0, 1, 0, 0];
for (let pixel = 0; pixel < pixels; pixel++) {
  const at = pixel * plain.channels;
  const own = [0, 1, 2].map((c) => (plain.pixels[at + c] ?? 0) / 255);
  const here = [0, 1, 2].map((c) => shown.pixels[at + c] ?? 0);
  const right = curve(own);
  // How far the curve carries the two runs' own difference.
  const carried = between === 0 ? [0, 0, 0] : carriedBy(own, right);
  let worst = 0;
  for (const [c, value] of right.entries()) {
    const [is, exact] = [here[c] ?? 0, 255 * value];
    // Farther from the exact value than rounding takes it, or, with the dither, than that and a step.
    worst = Math.max(worst, Math.abs(is - exact) - (dither ? 1.5 : 0.5) - (carried[c] ?? 0));
    dithered += dither && is !== Math.round(exact) ? 1 : 0;
    blacked += between > 0 ? 0 : exact < 0.5 - NEAR ? (is === 0 ? 0 : 1) : exact > 0.5 + NEAR && is === 0 ? 1 : 0;
    lost = Math.max(lost, (own[c] ?? 0) * 255 - is);
    gained = Math.max(gained, is - (own[c] ?? 0) * 255);
  }
  if (bright(own) <= START) {
    under++;
    moved += here.some((is, c) => Math.abs(is - 255 * (own[c] ?? 0)) > between + (dither ? 1.01 : 0.01)) ? 1 : 0;
  } else {
    least = Math.min(least, bright(right) / bright(own));
  }
  if (worst > NEAR) off++;
  if (worst > most) [most, mostAt] = [worst, pixel];
}
console.log(
  `${said.join(',')}: ${pixels} pixels, ${off} off the curve, most ${most.toFixed(2)} steps past rounding at ` +
    `(${mostAt % plain.width}, ${Math.floor(mostAt / plain.width)}); ${under} no brighter than ${START.toFixed(3)}, ` +
    `of them ${moved} changed; above it the least left of a brightness is ${least.toFixed(4)}; a channel lost up to ` +
    `${lost.toFixed(0)} and gained up to ${gained.toFixed(0)} of 255` +
    (dither ? `; the dither moved ${((100 * dithered) / (3 * pixels)).toFixed(1)} % of the channels` : '') +
    `; ${blacked} black or lit against the rule`,
);
// A dither that moves nothing is none.
process.exit(off === 0 && moved === 0 && blacked === 0 && (!dither || dithered > 0) ? 0 : 1);
