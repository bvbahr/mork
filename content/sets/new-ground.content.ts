// Playable faceted ground built from the map: the base set with `faceted` enabled, starting in daylight on
// the gravel road looking north toward the first village, with two zombies ahead along the road.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

// Not written inline: the base's worldgen has no `faceted`, which a literal's excess check would refuse.
const changes = {
  'worldgen.json': {
    faceted: added(true),
  },
  'time.json': {
    day: { start_hour: 10 },
  },
  'server.json': {
    players: {
      // Open gravel road 150 m south of the first village, heading -14 deg (almost due +z, the default yaw).
      spawn_x: -692,
      spawn_z: 316,
      spawn_spacing_voxels: 8,
    },
    world: {
      mobs: {
        'demo:road_1': added({ kind: 'mork.bestiary:zombie_1', x: -696, z: 336, heading_deg: 180 }),
        'demo:road_2': added({ kind: 'mork.bestiary:zombie_1', x: -704, z: 364, heading_deg: 180 }),
      },
    },
  },
};

export default change(base, changes);
