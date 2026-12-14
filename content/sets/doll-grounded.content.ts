// The doll's size against the world, grounded by play (`harness run doll-grounded`): a second player, the first
// to join, stands where the server spawns it, on the highest solid voxel its box covers; the windowed client
// draws it as any other player and looks at it from the player's eye height a few metres off. The spawn is a
// level pad of the shipped world's terrain seed, voxel column (-29, -48), whose top face is at -34.5 m, with
// terraces one and two voxels higher from four and seven voxels along -x. Viewpoints are in world metres: the
// doll's column centre is (-14.25, -23.75), and its eye 1.708 m over the pad is at -32.792 m.
// These numbers hold for the base set's terrain seed and the doll's rig: a change to either moves them.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'server.json': {
    // The watched player's headless client has no orderly stop, so it is stopped once the view is shot: its
    // session is counted lost sooner, so the run does not wait the shipped while for it.
    idle_timeout_ms: 2000,
    players: { spawn_x: -29, spawn_z: -48 },
  },
  'client.json': {
    window: { width: 2560, height: 1440 },
    // No crowd: the doll is the other player.
    world: { actors: 0 },
  },
  'view.json': {
    render: { width: 2560, height: 1440 },
    camera: {
      travel_ms: 500,
      viewpoints: [
        // 4 m off along +x and +z, looking down at the doll's middle and past it to the terraces.
        { name: 'corner', eye_m: [-11.45, -32.792, -20.95], target_m: [-14.25, -33.6, -23.75], hold_ms: 1000 },
        // 5 m off along +x, the terraces behind the doll along -x.
        { name: 'side', eye_m: [-9.25, -32.792, -23.75], target_m: [-14.25, -33.6, -23.75], hold_ms: 1000 },
      ],
    },
  },
});
