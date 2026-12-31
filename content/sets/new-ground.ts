// Playable faceted ground built from the map: the base set with `faceted` enabled, starting in daylight on
// the gravel road 150 m south of the first village (`places.ts`'s `road_spawn`, heading -12 deg), without mobs.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';
import places from './places.ts';

// Open gravel road 150 m south of the first village, heading -12 deg (almost due +z, the default yaw).
const [SPAWN_X, SPAWN_Z] = places.road_spawn.spawn;
export const NEW_GROUND_SPAWN_VOXELS = { x: SPAWN_X, z: SPAWN_Z };
// Ground height at the road spawn, in metres: the top of its topmost voxel.
export const NEW_GROUND_M = (places.road_spawn.ground + 1) / 2;

// The base's viewpoints were about the origin, where its players spawned: a client that looks from one asks for chunks
// at `visit.centre`, which the server refuses far from the player. Each is moved to the spawn as it was, but for
// `cave`: the map has no dark place within the view, so it looks across the floor of the nearest house.
const viewpoints = [
  { name: 'near', eye_m: [-350.5, 11, 161.5], target_m: [-340.5, 4, 171.5], hold_ms: 1500 },
  { name: 'far', eye_m: [-356.5, 18, 161.5], target_m: [-336.5, 8, 181.5], hold_ms: 1500 },
  { name: 'horizon', eye_m: [-352.5, 44, 189.5], target_m: [-224.5, 20, 205.5], hold_ms: 1500 },
  { name: 'cave', eye_m: [-333.5, 6, 227.5], target_m: [-330, 5.6, 227.5], hold_ms: 1500 },
];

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
  // The chunk the road spawn is in.
  'client.json': { visit: { centre: [-45, 0, 20] } },
  'view.json': { camera: { viewpoints } },
};

export default change(base, changes);
