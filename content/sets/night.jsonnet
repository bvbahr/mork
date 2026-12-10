// Night evidence (scripts/sky.sh night): the window runs' short view distance, its world started at midnight,
// so the open sky is the moon's and caves are black; day.jsonnet is the same at noon.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'short-view-distance.jsonnet', {
  'time.json': { day: { start_hour: 0 } },
})
