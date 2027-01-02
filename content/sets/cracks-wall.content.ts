// The GPU's worst wall of cracks (`harness run frame-cracks-wall`): the -x face of `places.shops`'s brick shop
// (`x = -10638, y = 10..17, z = 7676..7691`) filling the picture at the measured view, the run's 64 cracks on it.
import { change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.shops.spawn;
const measure = { warmup_ms: 3000, window_ms: 20000, least_frames: 1200, longest_ms: 60000 };
// Not written inline: the base's viewpoints have no `measure`, which a literal's excess check would refuse.
const wall = { name: 'wall', eye_m: [-5322.2, 7.0, 3842.0], target_m: [-5319.0, 7.0, 3842.0], hold_ms: 1500, measure };

export default change(newGround, {
  'view.json': { camera: { viewpoints: [wall] } },
  'client.json': { visit: { centre: [-665, 0, 480] } },
  'server.json': { players: { spawn_x: X, spawn_z: Z } },
  'time.json': { day: { start_hour: 12 } },
});
