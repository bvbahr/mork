// Action evidence (`harness run action`, whose seats are in tools/harness/src/run/frame_run.rs): three scripted
// players stand side by side in the seats of the pitch set (`places.stage`), two of them breaking and placing at the
// ground ahead of them, the third standing by, and a fourth client shoots their dolls striking. The builders build
// every few ticks at differing beats (`ACTION`'s seats), and the viewpoints hold for differing spans, so the shots
// catch strikes at several phases. The client draws no crowd, so the dolls are the players'.
import { change } from '../lib/overlay.ts';
import { narrowedView } from '../lib/view_distance.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.stage.spawn;
const Y = places.stage.ground;
const x = (X + 0.5) / 2;
const z = (Z + 0.5) / 2;
const floor = (Y + 1) / 2;
const view = narrowedView(newGround['client.json'].world.view_distance, { horizontal_m: 16, vertical_m: 16 });

const hold = (name: string, eye: number[], ms: number) => ({
  name,
  eye_m: eye,
  target_m: [x, floor + 1, z],
  hold_ms: ms,
});

export default change(newGround, {
  'time.json': { day: { start_hour: 19 } },
  'server.json': {
    // The seated players' headless clients have no orderly stop, so they are stopped once the view is shot:
    // their sessions are counted lost sooner, so the run does not wait the shipped while for them.
    idle_timeout_ms: 2000,
    players: { spawn_x: X - 4, spawn_z: Z, spawn_spacing_voxels: 4 },
  },
  'client.json': {
    window: { width: 1920, height: 1080 },
    visit: { centre: [Math.floor(X / 16), Math.floor(Y / 16), Math.floor(Z / 16)] },
    world: { actors: 0, view_distance: view },
  },
  'view.json': {
    render: { width: 1920, height: 1080 },
    fov_y_degrees: 40,
    camera: {
      travel_ms: 500,
      viewpoints: [
        hold('quarter', [x + 5, floor + 2.5, z + 4.5], 1000),
        hold('quarter-later', [x + 5, floor + 2.5, z + 4.5], 230),
        hold('profile', [x + 6, floor + 2.0, z + 2.0], 1000),
        hold('profile-later', [x + 6, floor + 2.0, z + 2.0], 110),
      ],
    },
  },
});
