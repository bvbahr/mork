// glow.jsonnet with a second, dimmer glowstick of another colour in the kit's second slot, which the watched
// player takes into its hand (scripts/glow.sh glow-hand): its amber pad, smaller than glow's green one, shows the
// change of hand, while the spawn kit holds one light alone.
local ids = import '../packs.libsonnet';
local overlay = import '../lib/overlay.libsonnet';

local dim = ids.chemicalLights + ':dim_glowstick';

overlay.change(import 'glow.jsonnet', {
  'items.json': {
    kinds: { [dim]: overlay.new({ light: { shape: 'point', level: 6, colour: [255, 160, 60] } }) },
    spawn_kit: [ids.chemicalLights + ':glowstick', dim],
  },
})
