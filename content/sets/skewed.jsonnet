// A server whose packs differ from the shipped client's, which declines every join on its content.
local overlay = import '../lib/overlay.libsonnet';
local base = import 'base.jsonnet';

overlay.change(base, {
  'assets.json': { packs: base['assets.json'].packs + ['skelly.skewed'] },
})
