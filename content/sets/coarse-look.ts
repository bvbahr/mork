// The new ground at noon from viewpoints over `places.road_spawn` that look across the terrain's coarse rings, for the
// owner's look at where they start (`harness run coarse-look-48` / `-32`): every eye sits above the lookout top
// (`16.5 m`) with the ground below still held, and only the client's coarse steps differ between the sets
// (coarse-look-48.content.ts, coarse-look-32.content.ts).
import { change } from '../lib/overlay.ts';
import { heldView } from '../lib/view_distance.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.road_spawn.spawn;
const x = X / 2;
const z = Z / 2;

export function coarseLook(coarseBeyondM: [number, number]) {
  const { default: view } = newGround['client.json'].world.view_distance;
  return change(newGround, {
    'time.json': { day: { start_hour: 12 } },
    'client.json': { world: { view_distance: heldView(view, coarseBeyondM) } },
    'view.json': {
      camera: {
        viewpoints: [
          { name: 'east', eye_m: [x, 22, z], target_m: [x + 60, 14, z], hold_ms: 1500 },
          { name: 'north', eye_m: [x, 22, z], target_m: [x, 14, z + 60], hold_ms: 1500 },
          { name: 'down-west', eye_m: [x, 36, z], target_m: [x - 40, 6, z + 10], hold_ms: 1500 },
          { name: 'ridge', eye_m: [x - 20, 28, z - 20], target_m: [x + 30, 14, z + 30], hold_ms: 1500 },
          { name: 'horizon', eye_m: [x, 42, z + 24], target_m: [x + 128, 22, z + 40], hold_ms: 1500 },
        ],
      },
    },
  });
}
