// What tests of mechanisms run on (D-4YGMDV6C6WHJW46H): the test content pack's world and actors with the
// files every set has, and none of the base set's content packs, as it shares none of their
// blocks or kinds.
local ids = import '../packs.libsonnet';
local overlay = import '../lib/overlay.libsonnet';

overlay.change((import '../packs/mork.test.libsonnet') + (import 'common.libsonnet'), {
  'client.json': { controls: { place_block: ids.test + ':brick' } },
})
