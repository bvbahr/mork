// What tests of mechanisms run on (D-AMIDXHPWYNKEHYTE): the test content pack's world and actors with the
// files every set has, and none of the base set's content packs, as it shares none of their
// blocks or kinds.
import { ids } from '../packs.ts';
import { change } from '../lib/overlay.ts';
import testPack from '../packs/mork.test.ts';
import common from './common.ts';
import { navigationSizes } from './navigation.ts';

export default change({ ...testPack, ...common }, {
  'client.json': { controls: { place_block: `${ids.test}:brick` } },
  // A new player stands on the highest solid voxel of its column, and the test world floats rocks
  // a few voxels across, one over the origin, which a player stood on walks off at once. Along
  // this row the seats stand on the ground (server/src/actors.rs, the test set's spawn row).
  'server.json': { ...navigationSizes, players: { spawn_z: -24 } },
});
