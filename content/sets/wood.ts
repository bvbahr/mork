// The spot in the hill wood that the wood's sets stand at: voxel (-1249, 3155), inside the pine stand.
export const WOOD_SPAWN_VOXELS = { x: -1249, z: 3155 };
// Ground elevation at WOOD_SPAWN_VOXELS ((-624.25, 1577.75) m), probed via server spawn placement.
const WOOD_GROUND_M = 11.6;

// A player's eyes there, half a metre before the bench's player.
const X_M = WOOD_SPAWN_VOXELS.x / 2 + 0.25;
const Y_M = WOOD_GROUND_M + 1.6;
const Z_M = WOOD_SPAWN_VOXELS.z / 2 + 0.75;

// A viewpoint `over` metres above those eyes that looks along +z and up, by `rise` metres in 200.
export function lookingUp(name: string, over: number, rise: number) {
  return { name, eye_m: [X_M, Y_M + over, Z_M], target_m: [X_M, Y_M + over + rise, Z_M + 200], hold_ms: 1500 };
}
