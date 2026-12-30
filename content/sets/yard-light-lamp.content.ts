// The foot of a wall in a night without a moon by the spawn kit's glowstick, which a player before it has, under the never-darker check
// (`harness run yard-light-lamp`): that of the house east of the yard's, along which the natural ground ends inside the
// voxels before the wall and shuts them, so that a strip of the wall over it is lit from the voxels over those.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import yard from './yard.ts';

// The wall, the middle of its strip and the ground before it, in metres.
const WALL_M = -366;
const MIDDLE_M = 271.5;
const GROUND_M = 6.5;
const DARK = { sky_level: 0, sky_floor: 0 };

export default change(yard, {
  // By the base game's moon a glowstick is not what lights the foot of a wall.
  'time.json': { day: { start_hour: 0, phases: { [`${ids.dayCycle}:dawn`]: DARK, [`${ids.dayCycle}:night`]: DARK } } },
  'items.json': { spawn_kit: [`${ids.chemicalLights}:glowstick`] },
  'server.json': {
    // As in doll-grounded.content.ts: the watched player's client is stopped once the views are shot.
    idle_timeout_ms: 2000,
    players: { spawn_x: 2 * WALL_M - 3, spawn_z: 2 * MIDDLE_M },
  },
  'client.json': { visit: { centre: [WALL_M, GROUND_M, MIDDLE_M].map((metres) => Math.floor(metres / 8)) } },
  'view.json': {
    camera: {
      viewpoints: [
        {
          name: 'south',
          eye_m: [WALL_M - 1.5, GROUND_M + 0.9, MIDDLE_M + 2.5],
          target_m: [WALL_M, GROUND_M, MIDDLE_M],
          hold_ms: 1000,
        },
        {
          name: 'north',
          eye_m: [WALL_M - 1.5, GROUND_M + 0.9, MIDDLE_M - 2.5],
          target_m: [WALL_M, GROUND_M, MIDDLE_M],
          hold_ms: 500,
        },
      ],
    },
  },
});
