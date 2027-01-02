// What tests of mechanisms run on (D-AMIDXHPWYNKEHYTE): the test content pack's world and actors with the
// files every set has, and none of the base set's content packs, as it shares none of their
// blocks or kinds.
import { ids } from '../packs.ts';
import { added, change } from '../lib/overlay.ts';
import testPack from '../packs/mork.test.ts';
import common from './common.ts';

// What a server sizes navigation by, which this set's routing kinds need.
const navigationSizes = {
  capacity: {
    // A player in a pack's sight takes one slot, and so does each place a pack loses sight of one at; past the
    // slots the pool releases routes rather than grow (`server/src/nav`). The box is 5 chunks a side, as far
    // as the sim's reach holds ground around a player.
    nav_fields: added(8),
    nav_field_box: added([5, 5, 5]),
  },
  world: {
    // A tuning target for what builds take of a tick, not a bound on it: a predecessor direction
    // examined while a field settles a cell costs one unit, a graph column scan or edge test sixteen, each paid
    // for before it runs, across ticks. A build's look for its followers runs whole, one unit for each, and is
    // repaid from later ticks, so a tick can do more than this.
    nav_work_per_tick: added(4000),
  },
};

export default change({ ...testPack, ...common }, {
  'client.json': { controls: { place_block: `${ids.test}:brick` } },
  // A new player stands on the highest solid voxel of its column, and the test world floats rocks
  // a few voxels across, one over the origin, which a player stood on walks off at once. Along
  // this row the seats stand on the ground (server/src/actors.rs, the test set's spawn row).
  'server.json': { ...navigationSizes, players: { spawn_z: -24 } },
});
