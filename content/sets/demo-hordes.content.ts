// Hordes standing folded in the world until a player approaches them: the base set with twenty zombie herds seeded
// across a 4 km square about the start, starting in the morning so that the land and the unfolding crowd are seen
// whole by daylight. On the base land a quarter of neighbouring columns differ by two blocks or more, so neither a
// player nor a zombie can walk far without jumping; stepped ground (one-block steps at most, centred between the start
// and the first horde and covering the start, the 250 m south way, the horde's 16 m circle and at least 40 m beyond it
// on every side) gives a walkable approach while sitting as low as the base land and buildings beneath allow. Spawn
// spacing is narrowed so every seat starts on that way. The remaining nineteen herds of 8 to 96 stand on the land over
// the 4 km square, none nearer than 400 m, which is past the stepped ground's far corners. The 256 actor slots hold 8
// players and up to 248 live zombies at once. The base game places no herds.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';

const MID_M = { x: 2448, z: -12512 };
const START_M = { x: MID_M.x, z: MID_M.z - 125 };
const FIRST_HORDE_M = { x: MID_M.x, z: MID_M.z + 125 };
const ZOMBIE = `${ids.bestiary}:zombie_1`;

// Not written inline: the base's worldgen has no `stepped`, which a literal's excess check would refuse.
const stepped = {
  x: MID_M.x * 2,
  z: MID_M.z * 2,
  reach: 364,
  floor: 125,
  tile: 8,
  flat_x: START_M.x * 2 + 14,
  flat_z: START_M.z * 2,
  flat_reach: 18,
};
const worldgen = { 'worldgen.json': { stepped: added(stepped) } };

export default change(base, {
  ...worldgen,
  'server.json': {
    capacity: { actors: 256 },
    world: {
      herd_seeds: {
        'demo:first': added({
          kind: ZOMBIE,
          min_count: 48,
          max_count: 48,
          placement: { place: { x_m: FIRST_HORDE_M.x, z_m: FIRST_HORDE_M.z } },
        }),
        'demo:scattered': added({
          kind: ZOMBIE,
          min_count: 8,
          max_count: 96,
          placement: { area: { count: 19, area_side_m: 4000, clear_radius_m: 400 } },
        }),
      },
    },
    players: { spawn_x: START_M.x * 2, spawn_z: START_M.z * 2, spawn_spacing_voxels: 4 },
  },
  'time.json': { day: { start_hour: 9 } },
});
