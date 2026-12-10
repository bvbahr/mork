// glow.jsonnet with nothing in the hand (scripts/glow.sh glow-unlit): the spawn kit empty, so the pad is lit by the
// moon alone, the picture glow.jsonnet's is held against.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'glow.jsonnet', {
  'items.json': { spawn_kit: [] },
})
