// The zombie to watch hunt (the zombie slice's "the owner sees it hunt in play"): `new-ground` with two
// `mork.bestiary:zombie_1` ahead along the road from `places.road_spawn`, the first 10 m off the spawn so the
// first player to join has it within its 12 m sight by day. The base game places no mobs.
import { added, change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';

export default change(newGround, {
  'server.json': {
    world: {
      mobs: {
        'demo:road_1': added({ kind: 'mork.bestiary:zombie_1', x: -707, z: 351, heading_deg: 180 }),
        'demo:road_2': added({ kind: 'mork.bestiary:zombie_1', x: -711, z: 380, heading_deg: 180 }),
      },
    },
  },
  'time.json': { day: { start_hour: 19 } },
});
