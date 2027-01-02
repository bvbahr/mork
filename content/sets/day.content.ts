// Day evidence (`harness run sky-day`): a short view distance (40 m by 32 m) over `new-ground`'s road spawn, started
// at noon so the open sky is full and held terrain fades into day fog; night.content.ts is the same at midnight. Black
// caves are the enclosed sets' to show.
import { change } from '../lib/overlay.ts';
import { narrowedView } from '../lib/view_distance.ts';
import newGround from './new-ground.ts';

const view = narrowedView(newGround['client.json'].world.view_distance, { horizontal_m: 40, vertical_m: 32 });
const [near, far] = newGround['view.json'].camera.viewpoints;
// `new-ground`'s horizon looks from 44 m over ground at 6 m, past this set's 32 m vertical reach; this one looks over
// held ground into the fog, with terrain and sky both in view.
const horizon = { name: 'horizon', eye_m: [-352.5, 16, 167.5], target_m: [-352.5, 10, 207.5], hold_ms: 1500 };

export default change(newGround, {
  'client.json': { world: { view_distance: view } },
  'time.json': { day: { start_hour: 12 } },
  'view.json': { camera: { viewpoints: [near, far, horizon] } },
});
