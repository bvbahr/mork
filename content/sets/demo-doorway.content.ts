// A zombie at a real doorway: stopped within a metre beside the door it steps sideways at full pace, still facing you,
// and goes through (never twice while you stay put; stopped farther off, it stays there). The base set on a seed whose
// generated building has a door a body walks through, from open ground outside to the room inside (`nav/tests/doorway.rs`
// searches for it), with one `mork.bestiary:zombie_1` standing on the door's line six voxels south of it, facing in,
// and the spawn off to the west, out of its sight. The door is the building's two-voxel opening in its south wall, at
// x 164 and 165 on z 14, on a chunk row's edge two voxels short of the room. The base game places no mobs.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'server.json': {
    world: {
      terrain_seed: 1618033988947,
      mobs: {
        'demo:door': added({ kind: 'mork.bestiary:zombie_1', x: 165, z: 8, heading_deg: 0 }),
      },
    },
    players: { spawn_x: 150, spawn_z: 4 },
  },
});
