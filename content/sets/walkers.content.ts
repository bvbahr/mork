// Gait evidence (`harness run walkers`, whose seats are in tools/harness/src/run/frame_run.rs): six scripted
// players, each holding the keys of one way of moving from once it stands (client/src/launch.h, --hold and
// --pace), stand, step sideways, walk, back away, jump and run, and a seventh client shoots their dolls. A
// player that goes somewhere also holds a turn key, at this set's
// turn rate, so that it goes round on a circle and stays in its viewpoint: at a walk's pace, 0.3 of the way,
// 1.5 m/s, its circle's radius is 0.68 m; at a run's, 5 m/s, 2.27 m.
//
// The stage is a building's flat roof of the base set's terrain seed, voxels x 36 to 67 and z -204 to -177,
// whose top face is at -6.0 m (roof): the open ground nowhere has a level patch a run's circle fits on, and a doll
// stepping down a slope is off the ground as often as on it. The players spawn standing on the roof, the
// highest solid voxel of their columns, at voxel z -190 and x 36, 40, 44, 48, 52 and 56, in the order they
// join, the watching client's own player last, at 60. In metres the seats are at z -94.75 and x 18.25, 20.25,
// 22.25, 24.25, 26.25 and 28.25. One going forward, or backward turning the other way, goes round a centre
// +x of its seat; one stepping sideways round a centre +z of it, its circle reaching either side; the run's
// circle reaches 4.8 m along +x, short of the roof's edge at 34 m.
// These numbers hold for the base set's terrain seed: a change to it moves them.
import { change } from '../lib/overlay.ts';
import { narrowedView } from '../lib/view_distance.ts';
import base from './base.content.ts';

const view = narrowedView(base['client.json'].world.view_distance, { horizontal_m: 24, vertical_m: 16 });
const z = -94.75;
// The dolls' hips over the roof, where the viewpoints look.
const hips = -5.1;
const walk = 0.68;
const run = 2.27;
// The roof's top face.
const roof = -6.0;
// A viewpoint `off` metres along +z of what it looks at, which is at x and dz along z from the seats' row.
const at = (name: string, x: number, dz: number, off: number) => ({
  name,
  eye_m: [x, -4.2, z + dz + off],
  target_m: [x, hips, z + dz],
  hold_ms: 1000,
});

export default change(base, {
  'server.json': {
    // The seated players' headless clients have no orderly stop, so they are stopped once the view is shot:
    // their sessions are counted lost sooner, so the run does not wait the shipped while for them.
    idle_timeout_ms: 2000,
    players: { spawn_x: 36, spawn_z: -190, spawn_spacing_voxels: 4 },
  },
  'client.json': {
    window: { width: 1920, height: 1080 },
    visit: { centre: [3, -1, -12] },
    world: { actors: 0, view_distance: view },
  },
  'view.json': {
    render: { width: 1920, height: 1080 },
    fov_y_degrees: 35,
    camera: {
      travel_ms: 500,
      viewpoints: [
        // The six from in front and above, the run's circle included.
        { name: 'row', eye_m: [25.5, -0.5, -80.0], target_m: [25.5, hips, z], hold_ms: 1000 },
        at('idle', 18.25, 0, 3),
        at('strafe', 20.25, walk, 3),
        at('walk', 22.25 + walk, 0, 3),
        at('back', 24.25 + walk, 0, 3),
        // From just over the roof, its face edge on, so that a doll in the air shows clear of it.
        { name: 'jump', eye_m: [26.25, roof + 0.1, z + 7.5], target_m: [26.25, -4.6, z], hold_ms: 1000 },
        at('run', 28.25 + run, 0, 7.5),
      ],
    },
  },
});
