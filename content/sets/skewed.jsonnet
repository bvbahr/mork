// A server whose asset packs differ from the base set's: a client with an asset folder lacks the
// pack and declines the join; one without loads no kinds, fetches the content and plays on it.
local overlay = import '../lib/overlay.libsonnet';
local base = import 'base.jsonnet';

overlay.change(base, {
  'assets.json': { asset_packs: { 'skelly.skewed': overlay.new(std.repeat('0', 64)) } },
})
