// The mouth of a road's tunnel in a night without a moon by the spawn kit's glowstick, which a player before its west
// wall has, under the never-darker check (`harness run tunnel-lamp`). The tunnel's roof and parts of its walls
// are natural ground that leans out: digging makes none. The roof is out of the glowstick's reach, and the walls' parts
// are at its edge, so the view shows that such ground is lit, and core's tests how. The numbers hold for the map of the
// base set's terrain seed: a change to that moves them.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import newGround from './new-ground.ts';

// Where the player stands, in metres: on the ground before the mouth, under the open sky, as a player spawns.
const [X_M, Y_M, Z_M] = [-227.5, 29.5, 2137];
const DARK = { sky_level: 0, sky_floor: 0 };

export default change(newGround, {
  'time.json': { day: { start_hour: 0, phases: { [`${ids.dayCycle}:dawn`]: DARK, [`${ids.dayCycle}:night`]: DARK } } },
  'items.json': { spawn_kit: [`${ids.chemicalLights}:glowstick`] },
  'server.json': {
    // As in doll-grounded.content.ts: the watched player's client is stopped once the views are shot.
    idle_timeout_ms: 2000,
    // The map's own spacing would put the player on the hill beside the road, over the tunnel.
    players: { spawn_x: 2 * X_M, spawn_z: 2 * Z_M, spawn_spacing_voxels: 1 },
  },
  'client.json': {
    visit: { centre: [X_M, Y_M, Z_M].map((metres) => Math.floor(metres / 8)) },
    world: { actors: 0 },
    window: { width: 1280, height: 720 },
  },
  'view.json': {
    render: { width: 1280, height: 720 },
    camera: {
      travel_ms: 500,
      viewpoints: [
        { name: 'inside', eye_m: [-224.5, 32.5, 2139.5], target_m: [-227, 29.7, 2137], hold_ms: 1000 },
      ],
    },
  },
});
