// The window smoke run (window-smoke.sh): a software renderer draws the shipped view a few frames
// a second, so the visit is small.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'base.jsonnet', {
  'client.json': { visit: { chunks: { radius: 2 } } },
})
