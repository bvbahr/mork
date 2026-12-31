// Works the trial's haze out for itself, and holds what the client drew to it (task/air-and-sun).
//
//   node tools/light/haze.mjs <bare>.png <hazed>.light <hazed>.png <proof>.light <state>
//
// Four things of one still view, all of check runs under the same words but for these: a picture without the haze whose
// fog begins at the view's end, so that it shows each surface's own colour; the picture with it, and its dump, which
// says how far each pixel lies and whether light is there; and the dump of a run with `proof`, for its raw sky level.
// Each pixel of the second picture is held to within 2 of 255 of the rule over the first's: figures aside, whose haze
// is not by the pixel. It then says by distance what is left of a surface, read back out of the picture, beside what
// the rule leaves, and how far ground at the view's end is from the sky beside it.
//
// VIEW_M is the view's distance where it is not the measured tree's. The rule and the values are DESIGN.md's (skies.mjs
// too), and not taken from the client's. Leaves with 1 where one fails.
import { readDump, readPng } from './read.mjs';
import { apart, share, skyAt } from './skies.mjs';

/** @typedef {import('./skies.mjs').Vector} Vector */

/** @type {Record<string, { from: number, thickness: number, power: number }>} */
const AIR = {
  warm: { from: 6, thickness: 240, power: 1.25 },
  halfway: { from: 5, thickness: 200, power: 1.2 },
  cold: { from: 4, thickness: 160, power: 1.15 },
  study: { from: 6, thickness: 120, power: 1.25 },
};
// The view's distance, and the last share of the fog over which the haze turns to the sky's own colour.
const VIEW = Number(process.env['VIEW_M'] ?? 128);
const TO_SKY = 0.5;
const WITHIN = 2;
const FIGURE = 2;
const TABLE = [12, 24, 48, 80, 96, 112];

const [barePath, dumpPath, hazedPath, proofPath, state = 'warm'] = process.argv.slice(2);
const air = AIR[state];
if (!barePath || !dumpPath || !hazedPath || !proofPath || !air) {
  console.error('haze: a bare picture, a dump, its picture, a dump with `proof` and the state are needed');
  process.exit(2);
}
const [bare, hazed, dump, proof] = [readPng(barePath), readPng(hazedPath), readDump(dumpPath), readDump(proofPath)];
const { width, height, hour, maxLight, exponent, light, part } = dump;
const sky = skyAt(state, hour);
const start = (state === 'study' ? 5 / 8 : 3 / 4) * VIEW;

/** @type {Map<number, { up: number, down: number }>} by distance: the sums whose quotient is the share left */
const read = new Map(TABLE.map((metres) => [metres, { up: 0, down: 0 }]));
let [held, off, most, mostAt, unlit, shut, figures, late, joins, join] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
/** @type {[number, number]} */
let farthest = [0, 0];
/** @type {[number, number]} the sines of the lowest and the highest */
let joined = [1, -1];
/** @param {{ pixels: Uint8Array, channels: number }} picture @param {number} column @param {number} row @returns {Vector} */
const colour = ({ pixels, channels }, column, row) => {
  const at = (row * width + column) * channels;
  return [pixels[at] ?? 0, pixels[at + 1] ?? 0, pixels[at + 2] ?? 0];
};
/** @param {number} column @param {number} row */
const index = (column, row) => 4 * ((height - 1 - row) * width + column);

for (let row = 0; row < height; row++) {
  for (let column = 0; column < width; column++) {
    const at = index(column, row);
    const level = light[at] ?? 0;
    if (level < 0) continue;
    if ((part[at + 2] ?? 0) % 1024 === FIGURE) {
      figures++;
      continue;
    }
    const [x, y, z] = [light[at + 1] ?? 0, light[at + 2] ?? 0, light[at + 3] ?? 0];
    const metres = Math.hypot(x, y, z);
    const here = colour(hazed, column, row);
    const own = colour(bare, column, row);
    if (level === 0) {
      unlit++;
      off += apart(here, [0, 0, 0]) > 0 ? 1 : 0;
      continue;
    }
    // The other run may have ended before the last chunks of the view had come.
    if ((proof.light[at] ?? 0) < 0) {
      late++;
      continue;
    }
    const raw = proof.light[at + 3] ?? 0;
    const clear = 1 - share(metres, start, VIEW);
    const left = clear * Math.exp(-((Math.max(metres - air.from, 0) / air.thickness) ** air.power));
    const last = share(clear, TO_SKY, 0) * Math.min(raw, 1);
    const bright = Math.min(raw / maxLight, 1) ** (exponent / 2.2);
    const bearing = Math.atan2(z, x);
    const [horizon, behind] = [sky(bearing, 0), sky(bearing, y / metres)];
    /** @param {0 | 1 | 2} c */
    const haze = (c) => (horizon[c] * (1 - last) + behind[c] * last) * (bright * (1 - last) + last);
    /** @type {Vector} */
    const thick = [haze(0), haze(1), haze(2)];
    /** @param {0 | 1 | 2} c */
    const expected = (c) => own[c] * left + thick[c] * (1 - left);
    const far = apart(here, [expected(0), expected(1), expected(2)]);
    held++;
    if (raw === 0) {
      shut++;
      if (metres > farthest[0]) farthest = [metres, Math.max(...here)];
    }
    off += far > WITHIN ? 1 : 0;
    if (far > most) [most, mostAt] = [far, at / 4];
    for (const [middle, sums] of read) {
      if (Math.abs(metres - middle) > 0.5) continue;
      for (const c of /** @type {const} */ ([0, 1, 2])) {
        sums.up += (here[c] - thick[c]) * (own[c] - thick[c]);
        sums.down += (own[c] - thick[c]) ** 2;
      }
    }
    // Where the view ends, the ground is the sky beside it.
    if (clear > 0 || raw < 1) continue;
    for (const [c, r] of [[column, row - 1], [column - 1, row], [column + 1, row]]) {
      if (c === undefined || r === undefined || c < 0 || r < 0 || c >= width || (light[index(c, r)] ?? 0) >= 0) continue;
      joins++;
      joined = [Math.min(joined[0], y / metres), Math.max(joined[1], y / metres)];
      join = Math.max(join, apart(here, colour(hazed, c, r)));
    }
  }
}
console.log(
  `${state} at ${hour.toFixed(3)} h: ${held} pixels held to the rule, ${off} off it, most ${most.toFixed(2)} of 255 at ` +
    `(${mostAt % width}, ${height - 1 - Math.floor(mostAt / width)}); ${unlit} without light, ${figures} of figures, ${late} the other run lacks; ` +
    `${shut} lit without sky light, the farthest at ${farthest[0].toFixed(1)} m of ${VIEW} and ${farthest[1]} of 255 bright; ` +
    `${joins} places where the view's end meets the sky, up to ${join} apart` +
    (joins > 0 ? `, at sines of ${joined[0].toFixed(2)} to ${joined[1].toFixed(2)} over the horizon` : ''),
);
for (const [metres, { up, down }] of read) {
  if (down === 0) continue;
  const clear = 1 - share(metres, start, VIEW);
  const rule = clear * Math.exp(-((Math.max(metres - air.from, 0) / air.thickness) ** air.power));
  console.log(`  ${metres} m: ${(up / down).toFixed(3)} left, by the rule ${rule.toFixed(3)}`);
}
process.exit(held + unlit > 0 && off === 0 ? 0 : 1);
