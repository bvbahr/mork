// Works the trial's sky out for itself, and holds what the client drew to it (task/air-and-sun).
//
//   node tools/light/sky.mjs day <warm|halfway|cold|study>
//     the most a minute of the day moves the sky's colour, and the most two pixels side by side differ; and the most a
//     second of it does, on fewer ways, which a jump would move as far as a minute
//   node tools/light/sky.mjs <view>.light <view>.png <state> <x,y,z of the look> [clouds]
//     the picture of a check run under MORK_LIGHT=sky,<state>, at the dump's hour: each pixel of sky within 1 of 255 of
//     the rule, stars aside, and no two side by side further apart than that allows. With `clouds` only the sky below
//     them is held to it, and the steps above are told and not judged.
//
// The rule and the values are DESIGN.md's (skies.mjs). Leaves with 1 where one fails.
import { readDump, readPng } from './read.mjs';
import { apart, lookOf, skyAt, sunHeight } from './skies.mjs';

/** @typedef {import('./skies.mjs').Vector} Vector */

// The view of every still (content/local/view.ts), and its pictures' height.
const FOV = (70 * Math.PI) / 180;
const ROWS = 720;
// Rounded to 255ths, two pixels a hair apart may lie one further from each other than the rule's own step.
const ROUNDED = 1;

/** @param {string} state */
function overDay(state) {
  // A pixel is widest, as an angle, in the picture's middle.
  const pixel = (2 * Math.tan(FOV / 2)) / ROWS;
  let [minutes, minutesAt, pixels, pixelsAt] = [0, 0, 0, 0];
  for (let minute = 0; minute < 1440; minute++) {
    const [now, next] = [skyAt(state, minute / 60), skyAt(state, ((minute + 1) % 1440) / 60)];
    for (let turn = 0; turn < 72; turn++) {
      for (let rise = 0; rise <= 60; rise++) {
        const [bearing, angle] = [(turn * Math.PI) / 36, (rise * Math.PI) / 120];
        const here = now(bearing, Math.sin(angle));
        const step = apart(here, next(bearing, Math.sin(angle)));
        if (step > minutes) [minutes, minutesAt] = [step, minute];
        const beside = Math.max(
          apart(here, now(bearing, Math.sin(angle + pixel))),
          // The bearings crowd together overhead, where the glow is gone.
          apart(here, now(bearing + pixel / Math.max(Math.cos(angle), pixel), Math.sin(angle))),
        );
        if (beside > pixels) [pixels, pixelsAt] = [beside, minute];
      }
    }
  }
  let second = 0;
  for (let turn = 0; turn < 12; turn++) {
    for (let rise = 0; rise <= 6; rise++) {
      const [bearing, up] = [(turn * Math.PI) / 6, Math.sin((rise * Math.PI) / 12)];
      let before = skyAt(state, 24 - 1 / 3600)(bearing, up);
      for (let s = 0; s < 86_400; s++) {
        const now = skyAt(state, s / 3600)(bearing, up);
        second = Math.max(second, apart(before, now));
        before = now;
      }
    }
  }
  /** @param {number} minute */
  const at = (minute) => `${Math.floor(minute / 60)}:${String(minute % 60).padStart(2, '0')}`;
  console.log(
    `${state}: a minute moves the sky by up to ${minutes.toFixed(2)} of 255, at ${at(minutesAt)}, a second by up to ${second.toFixed(3)}; ` +
      `pixels side by side are up to ${pixels.toFixed(2)} apart, at ${at(pixelsAt)}`,
  );
  return second < 0.2 && pixels < 1;
}

/** @param {string} dumpPath @param {string} picturePath @param {string} state @param {number[]} toward
 * @param {boolean} clouds */
function picture(dumpPath, picturePath, state, toward, clouds) {
  const [dump, drawn] = [readDump(dumpPath), readPng(picturePath)];
  const { width, height } = dump;
  const [x = 0, y = 0, z = 0] = toward;
  const long = Math.hypot(x, y, z);
  const [fx, fy, fz] = [x / long, y / long, z / long];
  const level = Math.hypot(fx, fz);
  const [rx, rz] = [-fz / level, fx / level];
  const [ux, uy, uz] = [-rz * fy, rz * fx - rx * fz, rx * fy];
  const tall = Math.tan(FOV / 2);
  const sky = skyAt(state, dump.hour);
  const limit = clouds ? lookOf(state).from : 2;
  // They come out in the last half of dusk, and each is dimmed by the cloud over it.
  const stars = sunHeight(dump.hour) < -5;
  /** @type {(column: number, row: number) => boolean} */
  const isSky = (column, row) => (dump.light[4 * ((height - 1 - row) * width + column)] ?? 0) < 0;
  /** @type {(column: number, row: number) => Vector} */
  const colour = (column, row) => {
    const at = (row * width + column) * drawn.channels;
    return [drawn.pixels[at] ?? 0, drawn.pixels[at + 1] ?? 0, drawn.pixels[at + 2] ?? 0];
  };
  let [seen, held, off, starry, most, step, stepFree] = [0, 0, 0, 0, 0, 0, 0];
  for (let row = 0; row < height; row++) {
    for (let column = 0; column < width; column++) {
      if (!isSky(column, row)) continue;
      seen++;
      const across = ((2 * column + 1) / width - 1) * tall * (width / height);
      const down = (1 - (2 * row + 1) / height) * tall;
      const way = [fx + rx * across + ux * down, fy + uy * down, fz + rz * across + uz * down];
      const [wx = 0, wy = 0, wz = 0] = way;
      const up = wy / Math.hypot(wx, wy, wz);
      const here = colour(column, row);
      let beside = 0;
      if (column + 1 < width && isSky(column + 1, row)) beside = apart(here, colour(column + 1, row));
      if (row > 0 && isSky(column, row - 1)) beside = Math.max(beside, apart(here, colour(column, row - 1)));
      if (up >= limit) {
        stepFree = Math.max(stepFree, beside);
        continue;
      }
      const rule = sky(Math.atan2(wz, wx), up);
      // A star only ever adds, and there is none under a tenth of the way up.
      if (stars && up > 0.1 && here.every((value, c) => value >= (rule[c] ?? 0) - ROUNDED) && apart(here, rule) > ROUNDED) {
        starry++;
        continue;
      }
      held++;
      const far = apart(here, rule);
      off += far > ROUNDED ? 1 : 0;
      most = Math.max(most, far);
      // Beside a star the step is the star's.
      if (!stars || up <= 0.1) step = Math.max(step, beside);
    }
  }
  console.log(
    `${state} at ${dump.hour.toFixed(3)} h: ${seen} pixels of sky, ${held} held to the rule, ${off} off it, most ` +
      `${most.toFixed(2)} of 255; side by side up to ${step}; ${starry} of stars; over the clouds' limit up to ${stepFree}`,
  );
  return held > 0 && off === 0 && step <= 2;
}

const [first, second = 'warm', state = 'warm', toward = '', clouds] = process.argv.slice(2);
if (first === undefined) {
  console.error('sky: `day <state>`, or a dump, its picture, the state and the way of the look are needed');
  process.exit(2);
}
const holds = first === 'day' ? overDay(second) : picture(first, second, state, toward.split(',').map(Number), clouds === 'clouds');
process.exit(holds ? 0 : 1);
