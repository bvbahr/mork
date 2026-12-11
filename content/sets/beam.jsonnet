// The beam's measurement (scripts/frame-players.sh beam and beam-glow, task/beam): frame-eyes.jsonnet's eight seats
// with a flashlight in the spawn kit's second slot, so that the windowed client wields it from its eyes, its beam
// over the roof it builds at, beside the glowsticks of the seven others; or wields the glowstick like them. The
// flashlight is no item of the base set's until its cost is judged (the owner's core-then-measure, 2026-12-11).
local ids = import '../packs.libsonnet';
local overlay = import '../lib/overlay.libsonnet';

local flashlight = ids.chemicalLights + ':flashlight';

overlay.change(import 'frame-eyes.jsonnet', {
  'items.json': {
    kinds: {
      [flashlight]: overlay.new({
        light: { shape: { cone: { half_angle_degrees: 30, range_m: 20 } }, level: 15, colour: [255, 241, 216] },
      }),
    },
    spawn_kit: [ids.chemicalLights + ':glowstick', flashlight],
  },
})
