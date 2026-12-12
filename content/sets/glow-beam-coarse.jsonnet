// glow-beam.jsonnet with terrain meshed a step coarser from 1 m of the viewer and two from 2 m
// (scripts/glow.sh glow-beam-coarse), so that the flashlight's cone, which reaches 20 m, lights coarse faces:
// the never-darker check judges them against the voxels they stand for.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'glow-beam.jsonnet', {
  'client.json': { world: { view_distance: { coarse_beyond_m: [1, 2] } } },
})
