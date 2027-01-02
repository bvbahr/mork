// The doll's size against the world, grounded by play (`harness run doll-grounded`): a second player, the first to
// join, stands where the server spawns it on `places.doorsteps` (`[-2248, -65]`, ground top at `-1.0 m`), and the
// windowed client draws it as any other player from eye height (`0.708 m`) with the house's one- and two-voxel
// doorsteps (`[-2252, -61]` at `-0.5 m` and `[-2252, -60]` at `0.0 m`) behind it as the scale measure, since natural
// faceted land has no terraces.
import { change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.doorsteps.spawn;
const Y = places.doorsteps.ground;
const x = (X + 0.5) / 2;
const z = (Z + 0.5) / 2;
const floor = (Y + 1) / 2;
const eye = floor + 1.708;
const mid = floor + 0.9;

export default change(newGround, {
  'time.json': { day: { start_hour: 19 } },
  'server.json': {
    // The watched player's headless client has no orderly stop, so it is stopped once the view is shot: its
    // session is counted lost sooner, so the run does not wait the shipped while for it.
    idle_timeout_ms: 2000,
    players: { spawn_x: X, spawn_z: Z, spawn_spacing_voxels: 32 },
  },
  'client.json': {
    visit: { centre: [Math.floor(X / 16), Math.floor(Y / 16), Math.floor(Z / 16)] },
    window: { width: 2560, height: 1440 },
    // No crowd: the doll is the other player.
    world: { actors: 0 },
  },
  'view.json': {
    render: { width: 2560, height: 1440 },
    camera: {
      travel_ms: 500,
      viewpoints: [
        // 4 m off along +x and -z, looking down at the doll's middle and past it to the doorsteps.
        { name: 'corner', eye_m: [x + 2.8, eye, z - 2.8], target_m: [x, mid, z], hold_ms: 1000 },
        // 5 m off along +x, the doorsteps behind and right of the doll's profile.
        { name: 'side', eye_m: [x + 5, eye, z], target_m: [x, mid, z], hold_ms: 1000 },
      ],
    },
  },
});
