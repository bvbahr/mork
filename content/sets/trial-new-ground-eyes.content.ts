// The faceted ground alone from a player's eyes (`harness run frame-unsynced trial-new-ground-eyes`):
// `new-ground` without its two zombies, held on one measured viewpoint 1.6 m over the road at the spawn,
// looking along -14 deg, about toward the first village ((-382, 302.5) m) so the road, houses, farmland and hills
// stay in view out to the view distance. The bench player spawns 2 m behind the camera along the road so its
// own doll does not block the measured viewpoint.
import newGround, { NEW_GROUND_M, NEW_GROUND_SPAWN_VOXELS } from './new-ground.ts';
import { trialSet } from './trial.ts';

const [x, z] = [NEW_GROUND_SPAWN_VOXELS.x / 2, NEW_GROUND_SPAWN_VOXELS.z / 2];
const eye = [x, NEW_GROUND_M + 1.6, z];
// 200 m out along -14 deg, about toward the first village, level at eye height.
const target = [x - 48, NEW_GROUND_M + 1.6, z + 194];
const centre = eye.map((metres) => Math.floor(metres / 8));

export default trialSet(
  { name: 'eyes', eye_m: eye, target_m: target },
  {
    'client.json': { visit: { centre }, world: { actors: 0 } },
    'server.json': {
      players: {
        spawn_x: NEW_GROUND_SPAWN_VOXELS.x + 1,
        spawn_z: NEW_GROUND_SPAWN_VOXELS.z - 4,
      },
    },
  },
  newGround,
);
