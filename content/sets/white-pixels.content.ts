// Debug set for task/white-pixels (never merged): the base set at noon, its camera held at glow-cave-day's tunnel
// mouth and open basin, and stepped a few centimetres at a time, so that pinholes in terrain show against the
// clear colour, and whether they move with the camera.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

const tunnelEye = [-155.25, -16.8, 182.0];
const tunnelTarget = [-155.25, -17.0, 190.7];
const steps = [0, 1, 2, 3].map((i) => ({
  name: `tunnel-step-${i}`,
  eye_m: [tunnelEye[0] + 0.037 * i, tunnelEye[1] + 0.021 * i, tunnelEye[2] - 0.6 * i],
  target_m: tunnelTarget,
  hold_ms: 1500,
}));

export default change(base, {
  'time.json': { day: { start_hour: 12 } },
  'server.json': { players: { spawn_x: -311, spawn_z: 356 } },
  // Room for every face as its own quad (MORK_DEBUG_NO_MERGE), so the A/B runs mesh the same chunks.
  'client.json': { world: { view_distance: { horizontal_m: 64, vertical_m: 32 }, mesh_pages_per_column: [360, 105, 65] } },
  'view.json': {
    camera: {
      viewpoints: [
        { name: 'settle', eye_m: tunnelEye, target_m: tunnelTarget, hold_ms: 12000 },
        ...steps,
        { name: 'pit', eye_m: [-150.0, -6.0, 172.0], target_m: [-155.25, -16.0, 185.0], hold_ms: 1500 },
        { name: 'open', eye_m: [-150.0, -9.0, 158.0], target_m: [-160.0, -19.5, 164.0], hold_ms: 1500 },
        { name: 'ridge', eye_m: [-20, 20, -20], target_m: [30, 8, 30], hold_ms: 4000 },
      ],
    },
  },
});
