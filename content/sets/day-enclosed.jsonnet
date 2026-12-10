// Unlit evidence by day (scripts/sky.sh day-enclosed): day.jsonnet's noon world seen from inside a tunnel
// that no light reaches, every voxel of the view's air at level 0 of both channels, its walls up to
// 15.75 m off; the fog starts at 4 m, so the far walls lie deep in it. Level 0 draws black, fog or
// none; night-enclosed.jsonnet is the same at midnight.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'day.jsonnet', import 'enclosed.libsonnet')
