// A night horde on a faceted slope (`harness run new-ground-d256-night-lit`): 248 server-told zombies (as in
// `trial-new-ground-d256`) hunting the player who joins with the flashlight (`--hand 1`), framed from the
// player's eyes looking along +z so the beam falls on both the approaching horde and the rising slope.
// The spawn sits at the middle of chunk (-25, 265), on the open hillside below the ridge top
// (probed ground elevation 39.57 m, 248/248 zombies grounded with 0 in_air/blocked).
import { hordeServer, WAITING_ACTORS } from './horde.ts';
import newGround from './new-ground.ts';
import { trialSet } from './trial.ts';

const SLOPE_SPAWN_VOXELS = { x: -392, z: 4248 };
// Ground elevation at SLOPE_SPAWN_VOXELS ((-195.75, 2124.25) m), probed via server spawn placement.
const SLOPE_GROUND_M = 39.57;
const ZOMBIES = 248;

// Exact centre of the player's spawn voxel: camera stands 0.5 m ahead along +z so the player's own 0.3 m body
// sits behind the near plane while every zombie inside the 30 deg beam cone intersects the camera frustum.
const [px, pz] = [SLOPE_SPAWN_VOXELS.x / 2 + 0.25, SLOPE_SPAWN_VOXELS.z / 2 + 0.25];
const eye = [px, SLOPE_GROUND_M + 1.6, pz + 0.5];
const target = [px, SLOPE_GROUND_M + 1.6, pz + 20.5];
const centre = eye.map((metres) => Math.floor(metres / 8));

export default trialSet(
  { name: 'horde', eye_m: eye, target_m: target },
  {
    'actors.json': WAITING_ACTORS,
    'client.json': { visit: { centre }, world: { actors: 0 } },
    'server.json': hordeServer(ZOMBIES, SLOPE_SPAWN_VOXELS, { arcDeg: 140 }),
    'time.json': { day: { start_hour: 0 } },
  },
  newGround,
);
