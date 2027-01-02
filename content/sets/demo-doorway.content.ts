// A zombie at a real doorway: stopped within a metre beside the door it steps sideways at full pace, still facing you,
// and goes through (never twice while you stay put; farther off, it hits the wall). `new-ground` at `places.door`, a
// brick house of the first village whose two-voxel opening in its north wall stands on z 570 at x -700 and -699, with
// one `mork.bestiary:zombie_1` standing on the door's line six voxels north of it, facing in, and the spawn 15 voxels
// west of the line and 10 north, out of its sight. The base game places no mobs.
import { added, change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.door.spawn;
const [SPAWN_X, SPAWN_Z] = [X - 15, Z - 4];

export default change(newGround, {
  'client.json': { visit: { centre: [Math.floor(SPAWN_X / 16), 0, Math.floor(SPAWN_Z / 16)] } },
  'server.json': {
    world: {
      mobs: {
        'demo:door': added({ kind: 'mork.bestiary:zombie_1', x: X, z: Z, heading_deg: 0 }),
      },
    },
    players: { spawn_x: SPAWN_X, spawn_z: SPAWN_Z },
  },
  'time.json': { day: { start_hour: 19 } },
});
