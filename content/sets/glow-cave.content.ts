// Carried light in a cave (scripts/glow.sh glow-cave): glow.content.ts's watched player with the glowstick, spawned
// instead at voxel column (-311, 356) of the shipped world's terrain seed, on the lip of a pit whose floor runs
// on +z into a tunnel under rock. A player stands where it spawns, under the open sky, so glow.sh has it walk
// forward (+z, the way a new player faces): it drops into the pit and walks on until the tunnel, three voxels
// wide there, stops it at about z 190.7 m, feet at -18 m, some nine seconds in, where no sky light reaches its
// eye or the air for a voxel round it, as core's movement and the lit world found it. The viewpoints are in the
// tunnel behind it. glow-cave-unlit.content.ts is the same with an empty spawn kit. These numbers hold for the base
// set's terrain seed, worldgen and player habitus: a change to any moves them.
import { change } from '../lib/overlay.ts';
import glow from './glow.content.ts';

export default change(glow, {
  'server.json': { players: { spawn_x: -311, spawn_z: 356 } },
  'view.json': {
    camera: {
      viewpoints: [
        { name: 'behind', eye_m: [-155.25, -16.5, 187.75], target_m: [-155.25, -17.0, 190.7], hold_ms: 1000 },
        { name: 'above', eye_m: [-156.0, -14.8, 186.75], target_m: [-155.25, -17.0, 190.7], hold_ms: 1000 },
      ],
    },
  },
});
