// `trial-chase` on the ground of before, blocks of half a metre: the base set with the same horde, on ground laid as
// the told near crowd's is (trial.ts, CLEAR_CORNER_M), since the hills about the spawn stop a player who runs on. It
// is flat for the 24 m of the run and what the horde needs beside it, and steps of half a metre lie round that.
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';
import { hordeServer, WAITING_ACTORS } from './horde.ts';

const CORNER_VOXELS = { x: -2752, z: 2064 };
const FLOOR_VOXELS = 116;
const PLAYER_VOXELS = { x: CORNER_VOXELS.x + 8, z: CORNER_VOXELS.z + 8 };
const stepped = {
  ...CORNER_VOXELS,
  reach: 112,
  floor: FLOOR_VOXELS - 1,
  tile: 4,
  flat_x: CORNER_VOXELS.x,
  flat_z: CORNER_VOXELS.z + 32,
  flat_reach: 52,
};
// Not written inline: the base's worldgen has no `stepped`, which a literal's excess check would refuse.
const worldgen = { stepped: added(stepped) };
const centre = [PLAYER_VOXELS.x, FLOOR_VOXELS, PLAYER_VOXELS.z].map((voxels) => Math.floor(voxels / 16));

export default change(base, {
  'actors.json': WAITING_ACTORS,
  'client.json': { visit: { centre }, world: { actors: 0 } },
  'server.json': hordeServer(248, PLAYER_VOXELS),
  'time.json': { day: { start_hour: 10 } },
  'worldgen.json': worldgen,
});
