// A flashlight over coarse terrain (`harness run glow-beam-coarse`, `glow-beam-own-coarse`): terrain is meshed one step
// coarser from the chunks around the viewer's own, and two from a chunk past those, so that the flashlight's cone,
// which reaches 20 m, lights faces of both coarse levels, which the never-darker check judges against the voxels they
// stand for. Stands on `base` (the old ground) because the new ground has no coarse faces. A distance rounds up to
// whole chunks of 8 m, so 0 is the viewer's chunk alone and 8 m the ring round it. A passive `mork.bestiary:gorehorn`
// stands at voxel column (-29, -35), 6.5 m down the beam past the natural ridge at z -42..-38, so its legs and hands
// lie behind the ridge while its torso, head and forearms are lit. Every kind is drawn depth first so the check judges
// those draws too.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';
import { heldView } from '../lib/view_distance.ts';

const { default: view } = base['client.json'].world.view_distance;

export default change(base, {
  'server.json': {
    idle_timeout_ms: 2000,
    players: { spawn_x: -29, spawn_z: -48 },
    world: {
      mobs: {
        'glow-beam:half_hidden': added({ kind: 'mork.bestiary:gorehorn', x: -29, z: -35, heading_deg: 180 }),
      },
    },
  },
  'time.json': { day: { start_hour: 0 } },
  'client.json': {
    window: { width: 1280, height: 720 },
    world: {
      actors: 0,
      actor_depth_first_vertices: 1_000_000,
      view_distance: heldView(view, [0, 8]),
    },
  },
  'view.json': {
    render: { width: 1280, height: 720 },
    camera: {
      travel_ms: 500,
      viewpoints: [
        { name: 'corner', eye_m: [-11.45, -32.792, -20.95], target_m: [-14.25, -33.6, -23.75], hold_ms: 1000 },
        { name: 'across', eye_m: [-10.25, -32.2, -19.5], target_m: [-14.25, -32.6, -17.25], hold_ms: 1000 },
      ],
    },
  },
});
