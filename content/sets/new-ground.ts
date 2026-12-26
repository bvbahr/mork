// Playable faceted ground built from the map: the base set with `faceted` enabled, starting in daylight on
// the gravel road 150 m south of the first village (at (-382, 302.5) m, heading -14 deg), without mobs.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

// Open gravel road 150 m south of the first village, heading -14 deg (almost due +z, the default yaw).
export const NEW_GROUND_SPAWN_VOXELS = { x: -692, z: 316 };
// Ground height at the road spawn (6.02 m in square [-1, 0] of the faceted map), in metres.
export const NEW_GROUND_M = 6;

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
      spawn_x: NEW_GROUND_SPAWN_VOXELS.x,
      spawn_z: NEW_GROUND_SPAWN_VOXELS.z,
      spawn_spacing_voxels: 8,
    },
  },
};

export default change(base, changes);
