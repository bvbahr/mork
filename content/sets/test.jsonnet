// The test pack's world under the shipped local files: a product of its own, not an overlay of the
// shipped one, since it shares none of its blocks.
local ids = import '../packs.libsonnet';

(import 'base.jsonnet') + (import '../packs/mork.test.libsonnet') + {
  'client.json'+: { controls+: { place_block: ids.test + ':brick' } },
}
