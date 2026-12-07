// The far frame run (frame-far.sh): the view play is meant to reach, measured so that the gap
// between it and the one play ships is seen to close.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'base.jsonnet', {
  'client.json': {
    visit: { chunks: { radius: 9 } },
    world: { resident_chunks: 6912, columns: 441, mesh_pages: 32768 },
  },
  'view.json': { fog: { start_m: 48, end_m: 72 } },
})
