// A daytime horde on the faceted ground (`harness run frame-unsynced trial-new-ground-d256`): 248 zombies
// standing about the spawn and hunting the player who joins, the most `client.json`'s `world.remote_actors`
// (256, D-PAK4L33SHA4XJCYR) leaves beside the server's 8 player seats, so 249 actors are told and drawn.
// The spawn shifts 2 m southwest from new-ground's road spawn (-692, 316) to the middle of chunk (-44, 19) so
// every zombie in the 11 m ring lies within adjacent chunks (16 m sim reach).
import newGround, { NEW_GROUND_M } from './new-ground.ts';
import { told } from './trial.ts';

const HORDE_SPAWN_VOXELS = { x: -696, z: 312 };
const ZOMBIES = 248;

export default told(ZOMBIES, {
  source: newGround,
  spawn: HORDE_SPAWN_VOXELS,
  groundM: NEW_GROUND_M,
  centreAtEye: true,
});
