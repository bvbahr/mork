// Playable faceted ground built from the map: the new-ground base with two zombies ahead along the road.
import { added, change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';

export default change(newGround, {
  'server.json': {
    world: {
      mobs: {
        'demo:road_1': added({ kind: 'mork.bestiary:zombie_1', x: -696, z: 336, heading_deg: 180 }),
        'demo:road_2': added({ kind: 'mork.bestiary:zombie_1', x: -704, z: 364, heading_deg: 180 }),
      },
    },
  },
});
