// Hordes standing folded in the world and travelling between drawn goals: the base set with twenty zombie herds seeded
// across a 4 km square about the start, starting in the morning so that the land and the moving crowd are seen whole by
// daylight. Base rests (5 to 15 minutes) would keep a player waiting too long, so this set shortens rests to 30 to 60 s
// and narrows roam to 150 m. On the base land a quarter of neighbouring columns differ by two blocks or more, so
// neither a player nor a zombie can walk far without jumping; stepped ground (one-block steps at most, spanning the max
// 512-voxel reach to cover the start, the 250 m south way, and at least 150 m plus follow distance beyond the first
// horde's home on every side) gives a walkable arena while sitting as low as the base land and buildings beneath allow.
// Spawn spacing is narrowed so every seat starts on that way. The remaining nineteen herds of 8 to 96 stand on the land
// over the 4 km square, none nearer than 700 m, so none of their 150 m trips can lead onto the laid ground (whose south
// edge lies 480 m from the start). The 256 actor slots hold 8 players and up to 248 live zombies at once. The base game
// places no herds.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';

const MID_M = { x: 2256, z: -11584 };
const START_M = { x: MID_M.x, z: MID_M.z - 125 };
const FIRST_HORDE_M = { x: MID_M.x, z: MID_M.z + 125 };
const STEPPED_M = { x: MID_M.x, z: FIRST_HORDE_M.z - 26 };
const ZOMBIE = `${ids.bestiary}:zombie_1`;

// Not written inline: the base's worldgen has no `stepped`, which a literal's excess check would refuse.
const stepped = {
  x: STEPPED_M.x * 2,
  z: STEPPED_M.z * 2,
  reach: 512,
  floor: 195,
  tile: 8,
  flat_x: START_M.x * 2 + 14,
  flat_z: START_M.z * 2,
  flat_reach: 18,
};
const worldgen = { 'worldgen.json': { stepped: added(stepped) } };

export default change(base, {
  ...worldgen,
  'actors.json': {
    kinds: {
      [ZOMBIE]: {
        herd: { rest_min_s: 30.0, rest_max_s: 60.0, roam_radius_m: 150.0 },
      },
    },
  },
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
          placement: { area: { count: 19, area_side_m: 4000, clear_radius_m: 700 } },
        }),
      },
    },
    players: { spawn_x: START_M.x * 2, spawn_z: START_M.z * 2, spawn_spacing_voxels: 4 },
  },
  'time.json': { day: { start_hour: 9 } },
});
