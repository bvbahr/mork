// Playable faceted ground built from the map: the new-ground base with two zombies ahead along the road.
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
});
