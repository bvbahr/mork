// `trial-chase` inside the hill wood (`harness run chase <ticks> trial-chase-wood`): 248 zombies hunt a player who runs
// 24 m to and fro among pines, so that the server's tick holds what the trunks cost it: bodies stopped by them, and
// blows at the ones that stand in a hunter's way.
//
// The line along +z was searched for, not picked by eye: it goes through the middle of a chunk, keeps a body 1 m clear of
// every trunk and rises at most half a metre in one. It has 42 trees within 11 m, 21 of them in the ring the horde stands
// in. (The most found was 44, but with 14 in the ring.) The terrain seed and the map decide it.
import { change } from '../lib/overlay.ts';
import { hordeServer, WAITING_ACTORS } from './horde.ts';
import newGround from './new-ground.ts';

const PLAYER_VOXELS = { x: -808, z: 3448 };
// An eye's height there, in metres: the ground is near 18 m.
const EYE_M = [PLAYER_VOXELS.x / 2 + 0.25, 20, PLAYER_VOXELS.z / 2 + 0.25];

export default change(newGround, {
  'actors.json': WAITING_ACTORS,
  'client.json': { visit: { centre: EYE_M.map((metres) => Math.floor(metres / 8)) }, world: { actors: 0 } },
  'server.json': hordeServer(248, PLAYER_VOXELS),
});
