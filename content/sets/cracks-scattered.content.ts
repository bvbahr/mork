// The GPU's widest spread of cracks (`harness run frame-cracks-scattered`): from over the ground west of the
// base world's spawn, 64 chunks whose ground reaches their top voxel, one cracked block each, all in the picture.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

const measure = { warmup_ms: 3000, window_ms: 20000, least_frames: 1200, longest_ms: 60000 };
// The eye no higher than this: the client holds chunks only so far under the eye, and some of the cracked
// ground lies three chunks under zero.
// Not written inline: the base's viewpoints have no `measure`, which a literal's excess check would refuse.
const above = { name: 'above', eye_m: [-64, 31, -8], target_m: [-64, -6, -56], hold_ms: 1500, measure };

export default change(base, {
  'view.json': { camera: { viewpoints: [above] } },
  'client.json': { visit: { centre: [-8, 0, -8] } },
  'server.json': { players: { spawn_x: -128, spawn_z: -116 } },
  'time.json': { day: { start_hour: 12 } },
});
