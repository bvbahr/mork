// The zombie to watch hunt (the zombie slice's "the owner sees it hunt in play"): the base set with one
// `mork.bestiary:zombie_1` at a fixed point 10 m off the spawn, as the owner chose (one-fixed), so the
// first player to join has it within its 12 m sight by day. The base game places no mobs.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'server.json': {
    world: {
      mobs: {
        'demo:near': added({ kind: 'mork.bestiary:zombie_1', x: 8, z: 6, heading_deg: 0 }),
      },
    },
  },
});
