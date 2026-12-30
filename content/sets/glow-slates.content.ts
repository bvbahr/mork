// Carried light by night on a roof's trim (`harness run glow-slates`): trial-slate-house.content.ts's loft house at
// midnight, a player with the spawn kit's glowstick on its roof, seen from close by, so that most of what the light
// check judges is slates.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import house from './trial-slate-house.content.ts';

export default change(house, {
  'time.json': { day: { start_hour: 0 } },
  'items.json': { spawn_kit: [`${ids.chemicalLights}:glowstick`] },
  'server.json': {
    // As in doll-grounded.content.ts: the watched player's client is stopped once the views are shot.
    idle_timeout_ms: 2000,
    players: { spawn_x: -806, spawn_z: 541 },
  },
  'client.json': {
    visit: { centre: [-51, 1, 33] },
    world: { actors: 0 },
    window: { width: 1280, height: 720 },
  },
  'view.json': {
    render: { width: 1280, height: 720 },
    camera: {
      travel_ms: 500,
      viewpoints: [
        { name: 'near', eye_m: [-405.5, 14, 270.5], target_m: [-403.5, 11.8, 270.8], hold_ms: 1000 },
        { name: 'ridge', eye_m: [-405, 14.2, 272.5], target_m: [-403.6, 11.8, 271], hold_ms: 1000 },
      ],
    },
  },
});
