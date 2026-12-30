// Lays what two builds drew of one view side by side (task/air-and-sun, the light's trial).
//
//   node tools/light/compare.mjs <a>.light <b>.light          the light check's own numbers: the same surface at the
//                                                             same point in every pixel, its light within .002 levels
//   node tools/light/compare.mjs <a>.png <b>.png [within]     the pictures: every channel within so many of 255, or 0
//
// Leaves with 1 where they differ by more.
import { readDump, readPng } from './read.mjs';

// A tenth of what the check itself lets pass (TOLERANCE, core/src/world/light/check).
const LEVELS_APART = 0.002;
// LIGHT_CHECK_LOW_SHADE (client/src/light_check.h), which only a build that shades adds to a mark.
const LOW_SHADE = 1024;

const [one, other, within = '0'] = process.argv.slice(2);
if (one === undefined || other === undefined) {
  console.error('compare: two dumps or two pictures are needed');
  process.exit(2);
}
process.exit((one.endsWith('.png') ? pictures(one, other, Number(within)) : dumps(one, other)) ? 0 : 1);

/** @param {string} one @param {string} other @param {number} within */
function pictures(one, other, within) {
  const [a, b] = [readPng(one), readPng(other)];
  if (a.width !== b.width || a.height !== b.height || a.channels !== b.channels) {
    console.log('the pictures are of two sizes');
    return false;
  }
  let [differ, over, most, mostAt] = [0, 0, 0, 0];
  for (let pixel = 0; pixel < a.width * a.height; pixel++) {
    let apart = 0;
    for (let c = pixel * a.channels; c < (pixel + 1) * a.channels; c++) {
      apart = Math.max(apart, Math.abs((a.pixels[c] ?? 0) - (b.pixels[c] ?? 0)));
    }
    differ += apart > 0 ? 1 : 0;
    over += apart > within ? 1 : 0;
    if (apart > most) {
      [most, mostAt] = [apart, pixel];
    }
  }
  const at = `(${mostAt % a.width}, ${Math.floor(mostAt / a.width)})`;
  console.log(
    `${a.width * a.height} pixels, ${differ} differ, ${over} by more than ${within} of 255, most ${most} at ${at}`,
  );
  return over === 0;
}

/** @param {string} one @param {string} other */
function dumps(one, other) {
  const [a, b] = [readDump(one), readDump(other)];
  if (a.width !== b.width || a.height !== b.height || a.exponent !== b.exponent || Math.abs(a.hour - b.hour) > 0.1) {
    console.log(`the dumps are of two sizes, hours or curves: ${a.hour} and ${b.hour}`);
    return false;
  }
  /** @param {number} light @param {Dump} dump */
  const level = (light, dump) => dump.maxLight * light ** (1 / dump.exponent);
  let [surfaces, moved, lightDiffers, lightOver, most, mostAt, judged] = [0, 0, 0, 0, 0, 0, 0];
  for (let at = 0; at < a.light.length; at += 4) {
    const [lightA = 0, lightB = 0] = [a.light[at], b.light[at]];
    if (lightA < 0 && lightB < 0) {
      continue;
    }
    judged++;
    const marks = [a.part[at + 2] ?? 0, b.part[at + 2] ?? 0].map((mark) => mark % LOW_SHADE);
    if (
      lightA < 0 !== lightB < 0 ||
      marks[0] !== marks[1] ||
      a.part[at] !== b.part[at] ||
      a.part[at + 1] !== b.part[at + 1] ||
      a.part[at + 3] !== b.part[at + 3]
    ) {
      surfaces++;
      continue;
    }
    moved += [1, 2, 3].some((k) => a.light[at + k] !== b.light[at + k]) ? 1 : 0;
    const apart = Math.abs(level(lightA, a) - level(lightB, b));
    lightDiffers += lightA !== lightB ? 1 : 0;
    lightOver += apart > LEVELS_APART ? 1 : 0;
    if (apart > most) {
      [most, mostAt] = [apart, at / 4];
    }
  }
  const where = `(${mostAt % a.width}, ${a.height - 1 - Math.floor(mostAt / a.width)})`;
  console.log(
    `${judged} pixels of the world: ${surfaces} of another surface, ${moved} at another point; the light differs in ` +
      `${lightDiffers}, in ${lightOver} by more than ${LEVELS_APART} levels, most ${most.toFixed(5)} at ${where}`,
  );
  return judged > 0 && surfaces === 0 && moved === 0 && lightOver === 0;
}

/** @typedef {import('./read.mjs').Dump} Dump */
