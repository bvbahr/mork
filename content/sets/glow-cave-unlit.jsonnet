// glow-cave.jsonnet with nothing in the hand (scripts/glow.sh glow-cave-unlit): the spawn kit empty, so the player
// in the tunnel is drawn by the cave's own light alone, as dark as the cave.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'glow-cave.jsonnet', {
  'items.json': { spawn_kit: [] },
})
