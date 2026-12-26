// The GPU's worst wall of cracks (`harness run frame-cracks-wall`): the +x face of cracks-look.ts's brick building
// filling the picture at the measured view, the run's cracks on it.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

const measure = { warmup_ms: 3000, window_ms: 20000, least_frames: 1200, longest_ms: 60000 };
// Not written inline: the base's viewpoints have no `measure`, which a literal's excess check would refuse.
const wall = { name: 'wall', eye_m: [-31.8, 9, -40], target_m: [-35, 9, -40], hold_ms: 1500, measure };

export default change(base, {
  'view.json': { camera: { viewpoints: [wall] } },
  'client.json': { visit: { centre: [-5, 0, -5] } },
  'server.json': { players: { spawn_x: -62, spawn_z: -70 } },
  'time.json': { day: { start_hour: 12 } },
});
