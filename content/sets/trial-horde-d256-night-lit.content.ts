// A lit night horde at arm's length (`harness run horde-d256-night-lit`): 248 server-told zombies hunting the player who
// joins with the flashlight (`--hand 1`), whose light shows them to the horde. All of them start ahead of the player and
// close in on them. The ground is laid over the base land, as demo-hordes.content.ts does and for its reason: so that a
// zombie can walk to the player from wherever it starts.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';
import { hordeServer, SPAWN_VOXELS } from './horde.ts';
import { trialSet } from './trial.ts';

// Steps of half a metre in squares of 2 m, as the lit crowd's ground (trial.ts), out to 55 m about the spawn, and flat
// to 14.5 m from it, 3.5 m past the farthest zombie. The floor is the lowest that clears the land and the buildings
// under it.
const stepped = {
  x: SPAWN_VOXELS.x,
  z: SPAWN_VOXELS.z,
  reach: 112,
  floor: 121,
  tile: 4,
  flat_x: SPAWN_VOXELS.x,
  flat_z: SPAWN_VOXELS.z,
  flat_reach: 30,
};
// Not written inline: the base's worldgen has no `stepped`, which a literal's excess check would refuse.
const worldgen = { 'worldgen.json': { stepped: added(stepped) } };

// The middle of the player's spawn voxel, and the eyes over the laid ground's top.
const [x, z] = [SPAWN_VOXELS.x / 2 + 0.25, SPAWN_VOXELS.z / 2 + 0.25];
const eyeY = (stepped.floor + 1) / 2 + 1.6;

// Half a metre ahead of the player's eyes, so that their own body, 0.3 m about them, is behind it, looking along +z as
// the beam does.
const eye_m = [x, eyeY, z + 0.5];
const viewpoint = { name: 'horde', eye_m, target_m: [x, eyeY, z + 20.5] };

// The zombies keep their first pause until the player has come. The server runs before the player joins, about 135 ticks
// on the reference machine, whose client takes 4 s to start, and with the shipped pauses of 2.5 to 5.5 s many of them
// had wandered off and turned away by then, and never saw the player.
const waiting = { pause_min_s: 30, pause_max_s: 60 };

const night = {
  'actors.json': { kinds: { [`${ids.bestiary}:zombie_1` as const]: { wander: waiting } } },
  'client.json': { visit: { centre: eye_m.map((metres) => Math.floor(metres / 8)) }, world: { actors: 0 } },
  'server.json': hordeServer(248, SPAWN_VOXELS, { arcDeg: 140 }),
  'time.json': { day: { start_hour: 0 } },
};

export default trialSet(viewpoint, night, change(base, worldgen));
