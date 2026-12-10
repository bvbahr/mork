// Day evidence (scripts/sky.sh day): the window runs' short view distance, its world started at noon, the
// open sky full and caves black; night.jsonnet is the same at midnight.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'short-view-distance.jsonnet', {
  'time.json': { day: { start_hour: 12 } },
})
