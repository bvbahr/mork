// glow-beam.jsonnet with terrain meshed one step coarser from the chunks around the viewer's own, and two from a chunk
// past those (scripts/glow.sh glow-beam-coarse), so that the flashlight's cone, which reaches 20 m, lights faces of
// both coarse levels: the never-darker check judges them against the voxels they stand for. A distance rounds up to
// whole chunks of 8 m, so 0 is the viewer's chunk alone and 8 m the ring round it.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'glow-beam.jsonnet', {
  'client.json': { world: { view_distance: { coarse_beyond_m: [0, 8] } } },
})
