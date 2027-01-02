// The change day-enclosed.content.ts and night-enclosed.content.ts make: one steep downward viewpoint over the floor
// of `places.tunnel` where every voxel of air and ground in view has sky light 0, reaching about 10 m along the floor
// (the tunnel's walls and roof are lost from the view, as natural ground walls and roof fail the light check;
// B-QYI6DDNBG4CLUAAI). The view distance shrinks to 15 m with the same fog share (`fogFrom(4 / 24)`), so the farthest
// floor lies as deep in the fog as the old 15.75 m walls lay in 24 m.
import { fogFrom, narrowedView } from '../lib/view_distance.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.tunnel.spawn;
const Y = places.tunnel.ground;
const view = narrowedView(newGround['client.json'].world.view_distance, { horizontal_m: 15, vertical_m: 15 });

export default {
  'server.json': { players: { spawn_x: X, spawn_z: 4265, spawn_spacing_voxels: 1 } },
  'client.json': {
    visit: { centre: [Math.floor(X / 16), Math.floor(Y / 16), Math.floor(Z / 16)] },
    world: { view_distance: { ...view, ...fogFrom(4 / 24) } },
  },
  'view.json': {
    camera: {
      viewpoints: [
        { name: 'enclosed', eye_m: [-221.4, 32.9, 2142.2], target_m: [-220.1, 29.0, 2144.5], hold_ms: 1500 },
      ],
    },
  },
};
