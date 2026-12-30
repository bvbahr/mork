// The town street that trial-town-street, trial-town-street-night-lit and trial-town-street-walk share: `new-ground`
// without zombies, its player joining on the asphalt road of the town at (-8561, 1352) m, facing +z along it. From
// there the road runs level and clear of houses for 100 m, and some thirty of the town's houses stand ahead within
// the view. These numbers hold for the base set's terrain seed and its map: a change to either moves them, and the
// walk's gate and the night's fail when the road is no longer there.
import { change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';

const SPAWN_VOXELS = { x: -17123, z: 2524 };
// The road's height along the street, in metres.
const ROAD_M = -1.34;

// 1.6 m over the road, half a metre ahead of the player, whose own doll so stays behind the near plane.
const [x, y, z] = [SPAWN_VOXELS.x / 2 + 0.25, ROAD_M + 1.6, SPAWN_VOXELS.z / 2 + 0.75];
const eye = [x, y, z];

// Level along the road, from a player's eyes.
export const viewpoint = { name: 'street', eye_m: eye, target_m: [x, y, z + 200] };

export default change(newGround, {
  'client.json': { visit: { centre: eye.map((metres) => Math.floor(metres / 8)) }, world: { actors: 0 } },
  'server.json': { players: { spawn_x: SPAWN_VOXELS.x, spawn_z: SPAWN_VOXELS.z } },
});
