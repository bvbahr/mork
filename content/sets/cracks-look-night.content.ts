// `harness run cracks-look-night`: cracks-look.ts at midnight, its building's views a storey higher, where the second
// player, on the roof with a lamp (a glowstick made strong and white), lights the walls and down the ladder's shaft.
// The ground outside is seen by the moon.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import look, { viewpoints } from './cracks-look.ts';

export default change(look, {
  'view.json': { camera: { viewpoints: viewpoints(4) } },
  'items.json': {
    kinds: { [`${ids.chemicalLights}:glowstick`]: { light: { level: 15, colour: [255, 241, 216] } } },
  },
  'server.json': { players: { spawn_x: -75, spawn_z: -79 } },
  'time.json': { day: { start_hour: 0 } },
});
