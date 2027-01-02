// The GPU's widest spread of cracks (`harness run frame-cracks-scattered`): from over `places.plain`, 64 chunks whose
// ground reaches their top voxel (`y = -1`, local height 15), one cracked block each, all in the picture.
import { change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.plain.spawn;
const Y = places.plain.ground;
const measure = { warmup_ms: 3000, window_ms: 20000, least_frames: 1200, longest_ms: 60000 };
// Not written inline: the base's viewpoints have no `measure`, which a literal's excess check would refuse.
const above = { name: 'above', eye_m: [692, 42, -74], target_m: [692, 0, -122], hold_ms: 1500, measure };

export default change(newGround, {
  'view.json': { camera: { viewpoints: [above] } },
  'client.json': { visit: { centre: [Math.floor(X / 16), Math.floor(Y / 16), Math.floor(Z / 16)] } },
  'server.json': { players: { spawn_x: X, spawn_z: Z } },
  'time.json': { day: { start_hour: 12 } },
});
