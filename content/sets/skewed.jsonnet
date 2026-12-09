// A server whose asset packs differ from the base set's, which declines every join on its content.
local overlay = import '../lib/overlay.libsonnet';
local base = import 'base.jsonnet';

overlay.change(base, {
  'assets.json': { asset_packs: { 'skelly.skewed': overlay.new(std.repeat('0', 64)) } },
})
