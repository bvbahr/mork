// First-person evidence (`harness run first-person`): one scripted player stands in the first seat of the pitch set
// (`places.stage`), facing +z on level road ground, and the windowed client sees from its eyes as play does: looking
// ahead, down at its legs, down as steeply as play allows, jumping, walking, running, breaking and placing. The client
// draws no crowd, so the only doll is the player's own.
import { change } from '../lib/overlay.ts';
import { narrowedView } from '../lib/view_distance.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.stage.spawn;
const Y = places.stage.ground;
const view = narrowedView(newGround['client.json'].world.view_distance, { horizontal_m: 24, vertical_m: 16 });

export default change(newGround, {
  'time.json': { day: { start_hour: 19 } },
  'server.json': { players: { spawn_x: X - 4, spawn_z: Z, spawn_spacing_voxels: 4 } },
  'client.json': {
    visit: { centre: [Math.floor(X / 16), Math.floor(Y / 16), Math.floor(Z / 16)] },
    world: { actors: 0, view_distance: view },
  },
});
