// The pack's course (slice/flow, step 4b): the doorway's building and spawn (`demo-doorway`) with a pack of eight
// `mork.bestiary:zombie_1` in two rows of four, a voxel apart, on the door's line six voxels south of it. They are
// pursuers of one kind, so they keep half a metre from one another as they go (separation, `server/src/spacing.rs`)
// instead of walking as one body. The world's capacity (eight players and eight mobs) holds exactly this pack.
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
