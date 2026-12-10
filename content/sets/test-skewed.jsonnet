// The test set with an asset pack that no asset folder holds: content a scenario's client holds none
// of until it fetches it from a server of it (server/tests/scenarios/cache.rs), which a client with an
// asset folder declines for the pack it lacks and one with none loads without kinds. Its local files
// are other than the test set's (another block placed, another UI grace), which a server of it never
// sends.
local ids = import '../packs.libsonnet';
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'test.jsonnet', {
  'assets.json': { asset_packs: { 'skelly.skewed': overlay.new(std.repeat('0', 64)) } },
  'client.json': { controls: { place_block: ids.test + ':dirt' } },
  'ui.json': { grace_ms: 101 },
})
