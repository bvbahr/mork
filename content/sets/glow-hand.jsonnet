// glow.jsonnet with a second, dimmer glowstick in the kit's second slot, which the watched player takes into its
// hand (scripts/glow.sh glow-hand): a change of hand shows as a dimmer pad than glow's, while the spawn kit holds
// one light alone.
local ids = import '../packs.libsonnet';
local overlay = import '../lib/overlay.libsonnet';

local dim = ids.chemicalLights + ':dim-glowstick';

overlay.change(import 'glow.jsonnet', {
  'items.json': {
    kinds: { [dim]: overlay.new({ light: { shape: 'point', level: 4, colour: [98, 255, 129] } }) },
    spawn_kit: [ids.chemicalLights + ':glowstick', dim],
  },
})
