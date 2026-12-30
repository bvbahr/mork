// The faceted ground alone (`harness run frame-unsynced trial-new-ground`): `new-ground` without its two
// zombies, held on one measured viewpoint 30 m over the road spawn, looking along the horizon toward the first
// village ((-382, 302.5) m, about along -14 deg) so the road, hills and houses stay in view as far as the view
// distance reaches.
import newGround, { NEW_GROUND_M, NEW_GROUND_SPAWN_VOXELS } from './new-ground.ts';
import { trialSet } from './trial.ts';

const [x, z] = [NEW_GROUND_SPAWN_VOXELS.x / 2, NEW_GROUND_SPAWN_VOXELS.z / 2];
const eye = [x, NEW_GROUND_M + 30, z];
// 200 m out along -14 deg toward the first village and 8 m down, matching `horizon` in trial.ts.
const target = [x - 48, NEW_GROUND_M + 22, z + 194];
// Start chunk subscriptions at the camera's chunk so join loads square [-1, 0] directly instead of [0, 0].
const centre = eye.map((metres) => Math.floor(metres / 8));

export default trialSet(
  { name: 'horizon', eye_m: eye, target_m: target },
  { 'client.json': { visit: { centre }, world: { actors: 0 } } },
  newGround,
);
