// The base set at noon from viewpoints that look across the terrain's coarse rings, for the owner's look at
// where they start (`harness run coarse-look-48` / `-32`): the same viewpoints and light for every distance, only the
// client's coarse steps differing between the sets (coarse-look-48.content.ts, coarse-look-32.content.ts).
import { change } from '../lib/overlay.ts';
import { heldView } from '../lib/view_distance.ts';
import base from './base.content.ts';

export function coarseLook(coarseBeyondM: [number, number]) {
  const { default: view } = base['client.json'].world.view_distance;
  return change(base, {
    'time.json': { day: { start_hour: 12 } },
    'client.json': { world: { view_distance: heldView(view, coarseBeyondM) } },
    'view.json': {
      camera: {
        viewpoints: [
          { name: 'east', eye_m: [0, 14, 0], target_m: [60, 6, 0], hold_ms: 1500 },
          { name: 'north', eye_m: [0, 14, 0], target_m: [0, 6, 60], hold_ms: 1500 },
          { name: 'down-west', eye_m: [0, 30, 0], target_m: [-40, 0, 10], hold_ms: 1500 },
          { name: 'ridge', eye_m: [-20, 20, -20], target_m: [30, 8, 30], hold_ms: 1500 },
          { name: 'horizon', eye_m: [0, 44, 24], target_m: [128, 20, 40], hold_ms: 1500 },
        ],
      },
    },
  });
}
