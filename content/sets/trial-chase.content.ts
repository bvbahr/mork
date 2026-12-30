// A horde that hunts a player who runs to and fro before it (`harness run chase`): `new-ground` by day with 248
// zombies, the player joining in their middle, 4 m beside `trial-border-walk`'s line. It runs 24 m along it, over
// the border of two map squares 20 m on, and back with its face to the horde (`--shuttle`). A zombie goes 2.8 m/s and
// a player 5, so a straight run would leave them behind, and one to and fro keeps them after it.
// (With 60 m a fifth of the horde's time went by out of the reach of its hunt.)
import { change } from '../lib/overlay.ts';
import { hordeServer, WAITING_ACTORS } from './horde.ts';
import newGround from './new-ground.ts';

// The middle of a chunk (horde.ts says why), and of the horde's ring: from beside it, the zombies on the far side stand
// past the 12 m they see and never hunt.
const PLAYER_VOXELS = { x: -88, z: -40 };
const EYE_M = [PLAYER_VOXELS.x / 2 + 0.25, 5, PLAYER_VOXELS.z / 2 + 0.25];

export default change(newGround, {
  'actors.json': WAITING_ACTORS,
  'client.json': { visit: { centre: EYE_M.map((metres) => Math.floor(metres / 8)) }, world: { actors: 0 } },
  'server.json': hordeServer(248, PLAYER_VOXELS),
});
