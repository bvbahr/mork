// The faceted ground inside a wooded hill (`harness run frame-unsynced trial-new-ground-wood`):
// `new-ground` without zombies, held on one measured viewpoint 1.6 m over the hill wood at voxel
// (-1249, 3155) looking along +z (heading 0 deg, straight through the pine stand). The bench player
// spawns at the spot 0.5 m behind the camera so its own doll sits behind the near plane and never
// blocks the measured viewpoint.
import newGround from './new-ground.ts';
import { trialSet } from './trial.ts';
import { lookingUp, WOOD_SPAWN_VOXELS } from './wood.ts';

const { eye_m: eye, target_m: target } = lookingUp('wood', 0, 0);
const centre = eye.map((metres) => Math.floor(metres / 8));

export default trialSet(
  { name: 'wood', eye_m: eye, target_m: target },
  {
    'client.json': { visit: { centre }, world: { actors: 0 } },
    'server.json': {
      players: {
        spawn_x: WOOD_SPAWN_VOXELS.x,
        spawn_z: WOOD_SPAWN_VOXELS.z,
      },
    },
  },
  newGround,
);
