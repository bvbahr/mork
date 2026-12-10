// What tests of mechanisms run on (D-4YGMDV6C6WHJW46H): the test content pack's world and actors with the
// files every set has, and none of the base set's content packs, as it shares none of their
// blocks or kinds.
local ids = import '../packs.libsonnet';
local overlay = import '../lib/overlay.libsonnet';

overlay.change((import '../packs/mork.test.libsonnet') + (import 'common.libsonnet'), {
  'client.json': { controls: { place_block: ids.test + ':brick' } },
  // A new player stands on the highest solid voxel of its column, and the test world floats a rock
  // a few voxels across over the origin, which a player stood on walks off at once. Along this row
  // no rock floats over a seat's ground at any spacing the tests give (32, 4, 2 and 0 voxels).
  'server.json': { players: { spawn_z: 9 } },
})
