// Action evidence (scripts/action.sh): three scripted players stand side by side in the seats of the pitch set
// (content/sets/pitch.content.ts), two of them breaking and placing at the ground ahead of them, the third standing by,
// and a fourth client shoots their dolls striking. The seats are 2 m apart along x, at x -15.25, -13.25 and -11.25 m,
// all at z -23.25 m, facing +z, on level ground. The builders build every few ticks at differing beats
// (scripts/action.sh), and the viewpoints hold for differing spans, so the shots catch strikes at several phases. The
// client draws no crowd, so the dolls are the players'.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

const hold = (name: string, eye: number[], ms: number) => ({
  name,
  eye_m: eye,
  target_m: [-13.25, -33.5, -23.25],
  hold_ms: ms,
});

export default change(base, {
  'server.json': { players: { spawn_x: -31, spawn_z: -47, spawn_spacing_voxels: 4 } },
  'client.json': {
    window: { width: 1920, height: 1080 },
    visit: { centre: [-2, -5, -3] },
    world: { actors: 0, view_distance: { horizontal_m: 16, vertical_m: 16 } },
  },
  'view.json': {
    render: { width: 1920, height: 1080 },
    fov_y_degrees: 40,
    camera: {
      travel_ms: 500,
      viewpoints: [
        hold('quarter', [-8.25, -32.0, -18.75], 1000),
        hold('quarter-later', [-8.25, -32.0, -18.75], 230),
        hold('profile', [-7.25, -32.5, -21.25], 1000),
        hold('profile-later', [-7.25, -32.5, -21.25], 110),
      ],
    },
  },
});
