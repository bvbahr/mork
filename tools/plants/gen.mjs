// Generates the binary plant mesh bundle embedded into the C client (`plants_meshes_bin`):
//
//   node tools/plants/gen.mjs <out.bin>
//
// Format (little-endian):
//   Header (20 B): u32 magic ('PLNT' = 0x504C4E54), u32 version (1), u32 shape_count (16),
//                  u32 form_count (2), u32 vertex_count
//   Table  (32 × 24 B): per (shape * 2 + form):
//                  u32 first, u32 count, f32 radius, f32 min_y, f32 max_y, f32 base_reach
//   Vertices (vertex_count × 40 B): 10 f32 per vertex (pos[3], normal[3], color[4])

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { VERTEX_FLOATS, elem } from './modelling.mjs';
import { FORM_COUNT, SHAPE_COUNT, buildPlantMeshes } from './shapes.mjs';

const MAGIC = 0x504c4e54;
const VERSION = 1;
const HEADER_BYTES = 20;
const ENTRY_BYTES = 24;

const outPath = process.argv[2];
if (outPath === undefined || outPath === '') {
  console.error('usage: node tools/plants/gen.mjs <out.bin>');
  process.exit(2);
}

const { entries, vertices } = buildPlantMeshes();
const vertexCount = vertices.length / VERTEX_FLOATS;
if (!Number.isInteger(vertexCount) || entries.length !== SHAPE_COUNT * FORM_COUNT) {
  throw new Error('plant mesh generator produced an inconsistent table');
}

const totalBytes = HEADER_BYTES + entries.length * ENTRY_BYTES + vertices.length * 4;
const buf = Buffer.allocUnsafe(totalBytes);
const view = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);

let at = 0;
view.setUint32(at, MAGIC, true); at += 4;
view.setUint32(at, VERSION, true); at += 4;
view.setUint32(at, SHAPE_COUNT, true); at += 4;
view.setUint32(at, FORM_COUNT, true); at += 4;
view.setUint32(at, vertexCount, true); at += 4;

for (const entry of entries) {
  view.setUint32(at, entry.first, true); at += 4;
  view.setUint32(at, entry.count, true); at += 4;
  view.setFloat32(at, entry.radius, true); at += 4;
  view.setFloat32(at, entry.minY, true); at += 4;
  view.setFloat32(at, entry.maxY, true); at += 4;
  view.setFloat32(at, entry.baseReach, true); at += 4;
}

for (let i = 0; i < vertices.length; i++) {
  view.setFloat32(at, elem(vertices, i), true);
  at += 4;
}

mkdirSync(dirname(outPath), { recursive: true });
writeFileSync(outPath, buf);
