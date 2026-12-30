// The test set with base's zombie at a real doorway, which `sim/doorway` stages: the test set's blocks and plot
// buildings are whole blocks, as the generator that builds them lays no facets. It is demo-doorway's building, spawn
// and zombie: the seed's plot building has a door a body walks through (`nav/tests/doorway.rs` searches for one), at
// x 164 and 165 on z 14, with the zombie on the door's line six voxels south of it and the spawn off to the west.
import { added, change } from '../lib/overlay.ts';
import bestiary from '../packs/mork.bestiary.ts';
import { ids } from '../packs.ts';
import test from './test.content.ts';

const zombie = `${ids.bestiary}:zombie_1` as const;

export default change(test, {
  'actors.json': { kinds: { [zombie]: added(bestiary.actors.zombie_1) } },
  'server.json': {
    world: {
      terrain_seed: 1618033988947,
      mobs: { 'demo:door': added({ kind: zombie, x: 165, z: 8, heading_deg: 0 }) },
    },
    players: { spawn_x: 150, spawn_z: 4 },
  },
});
