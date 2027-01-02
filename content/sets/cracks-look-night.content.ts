// `harness run cracks-look-night`: cracks-look.ts at midnight. Four headless players and the client's own stand along
// z = 7679 from x = -10639 in steps of 14 voxels (their columns held in `places.shops.tops`), each carrying a glowstick
// made strong and white: seat 0 lights the brick wall and windows, seat 1 stands on the roof lighting down the hatch to
// the ladder, and the client's own seat lights the concrete wall. The dirt outside is seen by the moon.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import look from './cracks-look.ts';

export default change(look, {
  'items.json': {
    kinds: { [`${ids.chemicalLights}:glowstick`]: { light: { level: 15, colour: [255, 241, 216] } } },
  },
  'server.json': { players: { spawn_x: -10639, spawn_z: 7679, spawn_spacing_voxels: 14 } },
  'time.json': { day: { start_hour: 0 } },
});
