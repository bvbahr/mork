// Carried light in a tunnel (`harness run glow-cave`): a watched player with the glowstick spawned under open sky on
// the road north of `places.tunnel` (`x = -444, z = 4265`), walking forward (+z) 11 m (`--stop-after 11`) until it
// stands still on the dark tunnel floor (`z = 2143.75 m`, feet at `29.5 m`, sky light 0). Views look steeply down at
// the carrier and the lit floor, avoiding both mouths (B-6DO6VXXXJZ2B7AKN); the tunnel's walls and roof are lost from
// the view as natural-ground walls and roof fail the light check (B-QYI6DDNBG4CLUAAI). The first view holds long enough
// for the carrier to stop whatever the load (L-FH5GKM55Y3M6E3HQ). glow-cave-unlit.content.ts is the same with an empty
// spawn kit.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import newGround from './new-ground.ts';
import places from './places.ts';

const [X, Z] = places.tunnel.spawn;
const Y = places.tunnel.ground;

export default change(newGround, {
  'time.json': { day: { start_hour: 0 } },
  'items.json': { spawn_kit: [`${ids.chemicalLights}:glowstick`] },
  'server.json': {
    idle_timeout_ms: 2000,
    players: { spawn_x: X, spawn_z: 4265, spawn_spacing_voxels: 1 },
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
        { name: 'behind', eye_m: [-222.0, 32.8, 2142.4], target_m: [-221.0, 29.5, 2144.3], hold_ms: 8500 },
        { name: 'above', eye_m: [-221.8, 33.3, 2142.8], target_m: [-220.8, 29.5, 2144.6], hold_ms: 1000 },
      ],
    },
  },
});
