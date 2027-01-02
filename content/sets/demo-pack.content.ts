// A pack at a door: the doorway's building and spawn (`demo-doorway`, `places.door`) with eight
// `mork.bestiary:zombie_1` in two rows of four, a voxel apart, on the door's line from six voxels north of it. They
// aim to keep half a metre apart as they go (`server/src/spacing.rs`) and give way at a door: one stopped within a
// metre beside it steps sideways at full pace, still facing you, and goes through (never twice while you stay put; one
// farther off hits the wall). The world's capacity (eight players and eight mobs) holds exactly this pack.
import { added, change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.door.spawn;
const [SPAWN_X, SPAWN_Z] = [X - 15, Z - 4];

const pack = Object.fromEntries(
  Array.from({ length: 8 }, (_, n) => [
    `demo:pack${n}`,
    added({ kind: 'mork.bestiary:zombie_1', x: X - 1 + (n % 4), z: Z + Math.floor(n / 4), heading_deg: 0 }),
  ]),
);

export default change(newGround, {
  'client.json': { visit: { centre: [Math.floor(SPAWN_X / 16), 0, Math.floor(SPAWN_Z / 16)] } },
  'server.json': {
    world: { mobs: pack },
    players: { spawn_x: SPAWN_X, spawn_z: SPAWN_Z },
  },
  'time.json': { day: { start_hour: 19 } },
});
