// Unlit evidence by night (scripts/sky.sh night-enclosed): day-enclosed.jsonnet's tunnel in night.jsonnet's
// midnight world.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'night.jsonnet', import 'enclosed.libsonnet')
