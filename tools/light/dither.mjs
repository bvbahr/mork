// Holds the dither of the trial's sky to its rule (task/air-and-sun).
//
//   node tools/light/dither.mjs <without>.png <with>.png <with>.light [apart]
//
// Two pictures of one still view, of a run without the word `dither` and of one with it, and what the second's check run
// kept (MORK_CHECK_DUMP), which says which pixels are sky. There a channel may lie a step of 255 from the first
// picture's and must do so somewhere; what is black in one is black in the other. All else is as without the word.
//
// The sun moves between two runs, and [apart] is how many steps the pictures of two like runs may lie from each other
// for that, 0 where it is not said. Leaves with 1 where a pixel is off.
import { readDump, readPng } from './read.mjs';

const [withoutPath, withPath, dumpPath, apart = '0'] = process.argv.slice(2);
if (!withoutPath || !withPath || !dumpPath) {
  console.error('dither: a picture without, one with, and the dump of the second are needed');
  process.exit(2);
}
const [without, dithered, dump] = [readPng(withoutPath), readPng(withPath), readDump(dumpPath)];
if ([without, dithered].some(({ width, height }) => width !== dump.width || height !== dump.height)) {
  console.error('dither: the pictures and the dump are not of one size');
  process.exit(2);
}
const between = Number(apart);
let [sky, off, elsewhere, blacked, moved] = [0, 0, 0, 0, 0];
for (let pixel = 0; pixel < dump.width * dump.height; pixel++) {
  const [x, y] = [pixel % dump.width, Math.floor(pixel / dump.width)];
  const isSky = (dump.light[4 * ((dump.height - 1 - y) * dump.width + x)] ?? 0) < 0;
  const channels = [0, 1, 2].map((c) => [
    without.pixels[pixel * without.channels + c] ?? 0,
    dithered.pixels[pixel * dithered.channels + c] ?? 0,
  ]);
  const most = Math.max(...channels.map(([a = 0, b = 0]) => Math.abs(a - b)));
  if (!isSky) {
    elsewhere += most > between ? 1 : 0;
    continue;
  }
  sky++;
  off += most > 1 + between ? 1 : 0;
  moved += most > 0 ? 1 : 0;
  blacked += between === 0 && channels.some(([a, b]) => (a === 0) !== (b === 0)) ? 1 : 0;
}
console.log(
  `${sky} pixels of sky, ${off} moved too far, ${blacked} black in one alone, ${moved} moved at all; ` +
    `${elsewhere} others changed`,
);
// A dither that moves nothing is none.
process.exit(sky > 0 && off === 0 && elsewhere === 0 && blacked === 0 && moved > 0 ? 0 : 1);
