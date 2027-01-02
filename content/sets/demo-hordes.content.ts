// Hordes standing folded in the world and travelling between drawn goals: `new-ground` in open country
// (`places.far_country`), with twenty zombie herds seeded across a 4 km square about the start, starting in the
// morning so that the land and the moving crowd are seen whole by daylight. Base rests (5 to 15 minutes) would keep a
// player waiting too long, so this set shortens rests to 30 to 60 s and narrows roam to 150 m. The first horde lives
// 250 m south of the spawn, with open walkable land between them and no building within its roam and follow reach;
// spawn spacing is narrowed so every seat starts on that way. The remaining nineteen herds of 8 to 96 stand on the
// land over the 4 km square, none nearer than 700 m, so none of their 150 m trips can reach the first horde's roam and
// follow reach. The 256 actor slots hold 8 players and up to 248 live zombies at once. The base game places no herds.
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [START_X, START_Z] = places.far_country.spawn;
const [[FIRST_X, FIRST_Z]] = places.far_country.homes.at;
const ZOMBIE = `${ids.bestiary}:zombie_1`;

export default change(newGround, {
  'client.json': { visit: { centre: [Math.floor(START_X / 16), 0, Math.floor(START_Z / 16)] } },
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
          placement: { place: { x_m: FIRST_X / 2, z_m: FIRST_Z / 2 } },
        }),
        'demo:scattered': added({
          kind: ZOMBIE,
          min_count: 8,
          max_count: 96,
          placement: { area: { count: 19, area_side_m: 4000, clear_radius_m: 700 } },
        }),
      },
    },
    players: { spawn_x: START_X, spawn_z: START_Z, spawn_spacing_voxels: 4 },
  },
  'time.json': { day: { start_hour: 9 } },
});
