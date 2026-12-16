// Debug set for task/white-pixels (never merged): the base set at noon, its camera held over the hills and cave
// mouths by the spawn, and stepped a few centimetres at a time, so that pinholes in terrain show against the
// clear colour (MORK_DEBUG_MAGENTA), and whether they move with the camera.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

const ridgeEye = [-20, 20, -20];
const ridgeTarget = [30, 8, 30];
const steps = [0, 1, 2, 3].map((i) => ({
  name: `ridge-step-${i}`,
  eye_m: [ridgeEye[0] + 0.037 * i, ridgeEye[1] + 0.021 * i, ridgeEye[2] + 0.029 * i],
  target_m: ridgeTarget,
  hold_ms: 1500,
}));

export default change(base, {
  'time.json': { day: { start_hour: 12 } },
  // Room for every face as its own quad (MORK_DEBUG_NO_MERGE), so the A/B runs mesh the same chunks.
  'client.json': { world: { view_distance: { horizontal_m: 64, vertical_m: 32 }, mesh_pages_per_column: [360, 105, 65] } },
  'view.json': {
    camera: {
      viewpoints: [
        { name: 'settle', eye_m: ridgeEye, target_m: ridgeTarget, hold_ms: 15000 },
        ...steps,
        { name: 'east', eye_m: [0, 14, 0], target_m: [60, 6, 0], hold_ms: 4000 },
        { name: 'north', eye_m: [0, 14, 0], target_m: [0, 6, 60], hold_ms: 4000 },
        { name: 'down-west', eye_m: [0, 30, 0], target_m: [-40, 0, 10], hold_ms: 4000 },
      ],
    },
  },
});
