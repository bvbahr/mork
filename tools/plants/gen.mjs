// Generates the binary plant mesh bundle embedded into the C client (`plants_meshes_bin`):
//
//   node tools/plants/gen.mjs <out.bin>
//
// Format (little-endian; client/src/plants_scene.c reads it):
//   Header (32 B): u32 magic ('PLNT' = 0x504C4E54), version, shape_count, form_count, vertex_count,
//                  index_count, stage_count, side_count
//   Table  (shapes * forms × 24 B): per (shape * forms + form), a whole plant:
//                  u32 first index, u32 index count, f32 radius, f32 min_y, f32 max_y, f32 base_reach
//   Struck (shapes * (1 + stages * sides) × 8 B): u32 first index, u32 index count. Of a tree, 0 is what
//                  no blow touches and 1 + (stage - 1) * sides + side the rest of it broken open;
//                  of a rock, 0 is empty and the others are the cracks over the whole rock
//   Vertices (vertex_count × 24 B): f32 pos[3], i8 normal[4], then u16 colour[3] with 1 or, on the
//                  ground, 0; or of a crack, whose place is its middle line's, i16 across[3] and
//                  its half width there on that side
//   Indices (index_count × 4 B): u32

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { SIDES, STAGES, brokenTree, crackedRock } from './damage.mjs';
import { VERTEX_FLOATS, elem } from './modelling.mjs';
import { BODY, FORM_COUNT, SHAPE_COUNT, SHAPE_NAMES, buildPlantMeshes, isTree } from './shapes.mjs';

/** @typedef {import('./modelling.mjs').Vec3} Vec3 */
/** @typedef {import('./damage.mjs').Corner} Corner */
/** @typedef {{ first: number, count: number }} Range */

const MAGIC = 0x504c4e54;
const VERSION = 2;
const HEADER_BYTES = 32;
const ENTRY_BYTES = 24;
const RANGE_BYTES = 8;
const VERTEX_BYTES = 24;
/** The most the bundle may take, on disk and on the GPU alike (`PLAN-damage-look.md`). */
const MOST_BYTES = 8 * 1024 * 1024;

const outPath = process.argv[2];
if (outPath === undefined || outPath === '') {
  console.error('usage: node tools/plants/gen.mjs <out.bin>');
  process.exit(2);
}

/** @type {Buffer[]} */
const packed = [];
/** @type {number[]} */
const indices = [];
/** The vertices one shape has so far, by their bytes: its broken forms share most of theirs.
 * @type {Map<string, number>} */
let known = new Map();

/** @param {Vec3} at @param {Vec3} n @param {(bytes: Buffer) => void} last */
function vertex(at, n, last) {
  const bytes = Buffer.alloc(VERTEX_BYTES);
  at.forEach((value, axis) => bytes.writeFloatLE(value, axis * 4));
  n.forEach((value, axis) => bytes.writeInt8(Math.round(value * 127), 12 + axis));
  last(bytes);
  const key = bytes.toString('latin1');
  let index = known.get(key);
  if (index === undefined) {
    index = packed.length;
    packed.push(bytes);
    known.set(key, index);
  }
  indices.push(index);
}

/** @param {Corner} corner */
function solid({ at, n, colour, lies }) {
  vertex(at, n, (bytes) => {
    [...colour, lies ? 0 : 1].forEach((value, i) => {
      if (value < 0 || value > 1) throw new Error(`colour ${value} is out of what a vertex holds`);
      bytes.writeUInt16LE(Math.round(value * 65535), 16 + i * 2);
    });
  });
}

/** @param {import('./damage.mjs').Crack} crack */
function crack({ n, line }) {
  /** @param {number} i @param {1 | -1} side */
  const edge = (i, side) => {
    const { at, across, half } = elem(line, i);
    vertex(at, n, (bytes) => {
      [...across, half].forEach((value, k) => bytes.writeInt16LE(Math.round(value * side * 32767), 16 + k * 2));
    });
  };
  for (let i = 0; i + 1 < line.length; i++) {
    edge(i, -1); edge(i + 1, -1); edge(i + 1, 1);
    edge(i, -1); edge(i + 1, 1); edge(i, 1);
  }
}

/** @param {() => void} write @returns {Range} */
function range(write) {
  const first = indices.length;
  write();
  return { first, count: indices.length - first };
}

const { entries, vertices } = buildPlantMeshes();
if (entries.length !== SHAPE_COUNT * FORM_COUNT) throw new Error('plant mesh generator produced an inconsistent table');

/** @type {Range[]} */
const ranges = [];
/** @type {Range[]} */
const struck = [];
for (let shape = 0; shape < SHAPE_COUNT; shape++) {
  known = new Map();
  const forms = Array.from({ length: FORM_COUNT }, (_, form) => {
    const { first, count } = elem(entries, shape * FORM_COUNT + form);
    return Array.from({ length: count }, (__, i) => {
      const v = vertices.slice((first + i) * VERTEX_FLOATS, (first + i + 1) * VERTEX_FLOATS);
      /** @param {number} from @returns {Vec3} */
      const three = (from) => [elem(v, from), elem(v, from + 1), elem(v, from + 2)];
      return { at: three(0), n: three(3), colour: three(6), lies: false };
    });
  });
  for (const corners of forms) ranges.push(range(() => corners.forEach(solid)));
  const full = elem(forms, 0);
  const { solids, maxY } = elem(entries, shape * FORM_COUNT);
  const name = elem(SHAPE_NAMES, shape);
  const whole = Array.from({ length: full.length / 3 }, (_, i) => ({
    points: full.slice(i * 3, i * 3 + 3).map((corner) => corner.at),
    colour: elem(full, i * 3).colour,
  }));
  if (isTree(shape)) {
    const { rest, wounds } = brokenTree({ name, salt: shape, whole, solids });
    for (const corners of [rest, ...wounds]) struck.push(range(() => corners.forEach(solid)));
  } else {
    const rock = { salt: shape, faces: whole.map((piece) => piece.points), radius: elem(BODY, shape), tall: maxY };
    for (const cracks of [[], ...crackedRock(rock)]) struck.push(range(() => cracks.forEach(crack)));
  }
}

const head = Buffer.alloc(HEADER_BYTES + ranges.length * ENTRY_BYTES + struck.length * RANGE_BYTES);
let at = 0;
/** @param {number} value */
const u32 = (value) => { at = head.writeUInt32LE(value, at); };
/** @param {number} value */
const f32 = (value) => { at = head.writeFloatLE(value, at); };
[MAGIC, VERSION, SHAPE_COUNT, FORM_COUNT, packed.length, indices.length, STAGES, SIDES].forEach(u32);
ranges.forEach(({ first, count }, i) => {
  const { radius, minY, maxY, baseReach } = elem(entries, i);
  [first, count].forEach(u32);
  [radius, minY, maxY, baseReach].forEach(f32);
});
for (const { first, count } of struck) [first, count].forEach(u32);

const bundle = Buffer.concat([head, ...packed, Buffer.from(Uint32Array.from(indices).buffer)]);
if (bundle.length > MOST_BYTES) throw new Error(`the plant meshes take ${bundle.length} bytes, over ${MOST_BYTES}`);
mkdirSync(dirname(outPath), { recursive: true });
writeFileSync(outPath, bundle);
