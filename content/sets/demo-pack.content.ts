// A pack at a door: the doorway's building and spawn (`demo-doorway`) with eight `mork.bestiary:zombie_1` in two rows
// of four, a voxel apart, on the door's line six voxels south of it. They aim to keep half a metre apart as they go
// (`server/src/spacing.rs`) and give way at a door: one stopped within a metre beside it steps sideways at full pace,
// still facing you, and goes through (never twice while you stay put; one stopped farther off stays there). The world's
// capacity (eight players and eight mobs) holds exactly this pack.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

const pack = Object.fromEntries(
  Array.from({ length: 8 }, (_, n) => [
    `demo:pack${n}`,
    added({ kind: 'mork.bestiary:zombie_1', x: 163 + (n % 4), z: 8 + Math.floor(n / 4), heading_deg: 0 }),
  ]),
);

export default change(base, {
  'server.json': {
    world: { terrain_seed: 1618033988947, mobs: pack },
    players: { spawn_x: 150, spawn_z: 4 },
  },
});
