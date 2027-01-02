// Gait evidence (`harness run walkers`, whose seats are in tools/harness/src/run/frame_run.rs): six scripted
// players, each holding the keys of one way of moving from once it stands (client/src/launch.h, --hold and
// --pace), stand, step sideways, walk, back away, jump and run, and a seventh client shoots their dolls. A
// player that goes somewhere also holds a turn key, at this set's turn rate, so that it goes round on a circle
// and stays in its viewpoint: at a walk's pace, 0.3 of the way, 1.5 m/s, its circle's radius is 0.68 m; at a
// run's, 5 m/s, 2.27 m.
//
// The stage is the even meadow of `places.meadow` (`[-782, 688]..[-742, 700]`, within one voxel of 5.5 m, clear of
// buildings and plants), wide enough for the six seats and the runner's circle.
import { change } from '../lib/overlay.ts';
import { narrowedView } from '../lib/view_distance.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.meadow.spawn;
const Y = places.meadow.ground;
const x0 = (X + 0.5) / 2;
const z = (Z + 0.5) / 2;
const floor = (Y + 1) / 2;
// The dolls' hips over the meadow, where the viewpoints look.
const hips = floor + 0.9;
const walk = 0.68;
const run = 2.27;
const view = narrowedView(newGround['client.json'].world.view_distance, { horizontal_m: 24, vertical_m: 16 });
// A viewpoint `off` metres along +z of what it looks at, which is at x and dz along z from the seats' row.
const at = (name: string, x: number, dz: number, off: number) => ({
  name,
  eye_m: [x, floor + 1.8, z + dz + off],
  target_m: [x, hips, z + dz],
  hold_ms: 1000,
});

export default change(newGround, {
  'time.json': { day: { start_hour: 19 } },
  'server.json': {
    // The seated players' headless clients have no orderly stop, so they are stopped once the view is shot:
    // their sessions are counted lost sooner, so the run does not wait the shipped while for them.
    idle_timeout_ms: 2000,
    players: { spawn_x: X, spawn_z: Z, spawn_spacing_voxels: 4 },
  },
  'client.json': {
    window: { width: 1920, height: 1080 },
    visit: { centre: [Math.floor((X + 12) / 16), Math.floor(Y / 16), Math.floor(Z / 16)] },
    world: { actors: 0, view_distance: view },
  },
  'view.json': {
    render: { width: 1920, height: 1080 },
    fov_y_degrees: 35,
    camera: {
      travel_ms: 500,
      viewpoints: [
        // The six from in front and above, the run's circle included.
        { name: 'row', eye_m: [x0 + 7.25, floor + 5.5, z + 14.75], target_m: [x0 + 7.25, hips, z], hold_ms: 1000 },
        at('idle', x0, 0, 3),
        at('strafe', x0 + 2, walk, 3),
        at('walk', x0 + 4 + walk, 0, 3),
        at('back', x0 + 6 + walk, 0, 3),
        // From just over the meadow, so that a doll in the air shows clear of it.
        { name: 'jump', eye_m: [x0 + 8, floor + 0.2, z + 7.5], target_m: [x0 + 8, floor + 1.4, z], hold_ms: 1000 },
        at('run', x0 + 10 + run, 0, 7.5),
      ],
    },
  },
});
