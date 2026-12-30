// A walk over the border of two map squares and back (`harness run border-walk`): `new-ground` without zombies, its
// player joining south of the border at z = 0, 48 m west of the one at x = 0, so that the view holds two columns of
// squares, facing +z along a line it walks for 960 m and walks back (`--shuttle`).
//
// The line was searched for, not picked by eye: a throwaway test walked the player's real body over the generated
// ground and plants of candidate lines along z near a border of squares in x, 40 m before a border in z to 920 m
// past it and back, and kept those it walked both ways without a stall; this is the first. The terrain seed and the
// map decide it, so a change to either moves it, and the walk's gate fails when the line is no longer clear.
//
// Why so far: the client keeps a square after the view has left it, until another of the same parity, two squares on,
// claims its slot. The view reaches 136 m (128 m and a chunk), so the far end must be 888 m or more past the border
// for the square behind to be let go, and the start within 136 m of it for it to be made again on the way back.
import { change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';

const SPAWN_VOXELS = { x: -96, z: -80 };
// An eye's height there, in metres: the ground is near 3 m.
const EYE_M = [SPAWN_VOXELS.x / 2 + 0.25, 5, SPAWN_VOXELS.z / 2 + 0.25];

export default change(newGround, {
  'client.json': { visit: { centre: EYE_M.map((metres) => Math.floor(metres / 8)) }, world: { actors: 0 } },
  'server.json': { players: { spawn_x: SPAWN_VOXELS.x, spawn_z: SPAWN_VOXELS.z } },
});
