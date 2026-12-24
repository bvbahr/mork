// The base set with a zombie that routes, for what measures and tests navigation on the base set's ground: the
// horde's own zombie walks straight (D-4CAVBY52XNUR55NB).
import { added, change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import base from './base.content.ts';
import { navigationSizes } from './navigation.ts';

export default change(base, {
  'actors.json': {
    kinds: {
      [`${ids.bestiary}:zombie_1`]: {
        // Routes round what steering stalls at: a drop of up to three voxels is walked off, a rise or a drop
        // costs a little more than level ground, and a diagonal what a straight step's diagonal is.
        navigation: added({
          drop_limit_m: 1.5,
          walk_cost: 10,
          diagonal_cost: 14,
          rise_cost: 6,
          drop_cost: 2,
          squeeze_cells: 2,
        }),
      },
    },
  },
  'server.json': navigationSizes,
});
