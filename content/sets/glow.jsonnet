// Carried light by night (scripts/glow.sh glow): doll-grounded.jsonnet's watched player on its level pad, the
// glowstick of the spawn kit in its hand, in a world started at midnight, so the pad is lit by the glowstick
// and the moon alone; glow-unlit.jsonnet is the same with an empty spawn kit.
local overlay = import '../lib/overlay.libsonnet';

overlay.change(import 'doll-grounded.jsonnet', {
  'time.json': { day: { start_hour: 0 } },
  'client.json': { window: { width: 1280, height: 720 } },
  'view.json': { render: { width: 1280, height: 720 } },
})
