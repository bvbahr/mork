// A tree and a rock beside a standing lamp by night, under the never-darker check (`harness run wood-light-lamp`): a
// player of the run stands before the spot and builds with lamps, the first between the two. Seen up from near the ground,
// as the check can't judge natural ground in its own shut voxel and a view of little else proves nothing.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import newGround from './new-ground.ts';

// The voxel column the lamp comes to stand in, 2 m before the builder, and the height of the ground there, in metres.
// The rock lies 2 m to one side of it and the tree, a dead one, 2 m to the other.
const LAMP_VOXELS = { x: -2406, z: 6481 };
const GROUND_M = 29.5;

const X_M = LAMP_VOXELS.x / 2 + 0.25;
const Z_M = LAMP_VOXELS.z / 2 + 0.25;

export default change(newGround, {
  'time.json': { day: { start_hour: 0 } },
  'server.json': {
    // As in doll-grounded.content.ts: the builder's client is stopped once the views are shot.
    idle_timeout_ms: 2000,
    players: { spawn_x: LAMP_VOXELS.x, spawn_z: LAMP_VOXELS.z - 4 },
  },
  'client.json': {
    controls: { place_block: `${ids.structures}:lamp` },
    visit: { centre: [X_M, GROUND_M, Z_M].map((metres) => Math.floor(metres / 8)) },
    world: { actors: 0 },
    window: { width: 1280, height: 720 },
  },
  'view.json': {
    render: { width: 1280, height: 720 },
    camera: {
      travel_ms: 500,
      viewpoints: [
        { name: 'both', eye_m: [X_M, GROUND_M + 0.8, Z_M + 5], target_m: [X_M, GROUND_M + 3, Z_M], hold_ms: 1500 },
        {
          name: 'rock',
          eye_m: [X_M - 0.7, GROUND_M + 0.4, Z_M - 0.3],
          target_m: [X_M - 2, GROUND_M + 0.6, Z_M - 0.7],
          hold_ms: 500,
        },
        {
          name: 'tree',
          eye_m: [X_M + 0.7, GROUND_M + 0.3, Z_M + 0.2],
          target_m: [X_M + 1.8, GROUND_M + 2.3, Z_M + 0.9],
          hold_ms: 500,
        },
      ],
    },
  },
});
