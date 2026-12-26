// Hordes standing folded in the world until a player approaches them: the base set with twenty zombie herds seeded
// across a 4 km square about the start, starting in the morning so that the land and the unfolding crowd are seen
// whole by daylight. The start sits on open ground of the base terrain with an open-ground corridor 250 m due south
// (+z, straight ahead at join) to the first fixed herd of 48, so a player walking south crosses the 160 m unfolding
// distance while the herd is still past the 96 m reach and arrives to find its zombies already standing there. The
// remaining nineteen herds of 8 to 96 are scattered over the 4 km square, none nearer than 300 m. The 256 actor slots
// hold 8 players and up to 248 live zombies at once. The base game places no herds.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';

const START_M = { x: 7360, z: -3584 };
const FIRST_HORDE_M = { x: START_M.x, z: START_M.z + 250 };
const ZOMBIE = `${ids.bestiary}:zombie_1`;

export default change(base, {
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
          placement: { area: { count: 19, area_side_m: 4000, clear_radius_m: 300 } },
        }),
      },
    },
    players: { spawn_x: START_M.x * 2, spawn_z: START_M.z * 2 },
  },
  'time.json': { day: { start_hour: 9 } },
});
