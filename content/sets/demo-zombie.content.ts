// The zombie to watch hunt (the zombie slice's "the owner sees it hunt in play"): the base set with two
// `mork.bestiary:zombie_1` placed round the spawn point, 10 m and 17 m off, so the first player to join
// has one within its 12 m sight by day and the other a short walk away. The base game places no mobs.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'server.json': {
    world: {
      mobs: {
        'demo:near': added({ kind: 'mork.bestiary:zombie_1', x: 8, z: 6, heading_deg: 0 }),
        'demo:far': added({ kind: 'mork.bestiary:zombie_1', x: -14, z: -10, heading_deg: 90 }),
      },
    },
  },
});
