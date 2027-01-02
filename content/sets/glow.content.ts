// Carried light by night (`harness run glow`): a watched player on the level road stage (`places.stage`), the
// glowstick of the spawn kit in its hand, in a world started at midnight, so the stage is lit by the glowstick and the
// moon alone; glow-unlit.content.ts is the same with an empty spawn kit. Every kind is drawn depth first here, whatever
// its vertices, so that the never-darker check judges those draws: a pixel of an actor that the light missed is marked
// in none (`ACTOR_FS_MARK`, client/src/actors_render.c).
import { change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.stage.spawn;
const Y = places.stage.ground;
const x = (X + 0.5) / 2;
const z = (Z + 0.5) / 2;
const floor = (Y + 1) / 2;
const eye = floor + 1.708;
const mid = floor + 0.9;

export default change(newGround, {
  'time.json': { day: { start_hour: 0 } },
  'server.json': {
    idle_timeout_ms: 2000,
    players: { spawn_x: X, spawn_z: Z, spawn_spacing_voxels: 32 },
  },
  'client.json': {
    visit: { centre: [Math.floor(X / 16), Math.floor(Y / 16), Math.floor(Z / 16)] },
    window: { width: 1280, height: 720 },
    world: { actors: 0, actor_depth_first_vertices: 1_000_000 },
  },
  'view.json': {
    render: { width: 1280, height: 720 },
    camera: {
      travel_ms: 500,
      viewpoints: [
        { name: 'corner', eye_m: [x + 2.8, eye, z + 2.8], target_m: [x, mid, z], hold_ms: 1000 },
        { name: 'side', eye_m: [x + 5, eye, z], target_m: [x, mid, z], hold_ms: 1000 },
      ],
    },
  },
});
