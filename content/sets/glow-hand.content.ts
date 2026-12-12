// glow.content.ts with a second, dimmer glowstick of another colour in the kit's second slot, which the watched
// player takes into its hand (scripts/glow.sh glow-hand): its amber pad, smaller than glow's green one, shows the
// change of hand, while the spawn kit holds one light alone.
import { ids } from '../packs.ts';
import { added, change } from '../lib/overlay.ts';
import glow from './glow.content.ts';

const dim = `${ids.chemicalLights}:dim_glowstick`;

export default change(glow, {
  'items.json': {
    kinds: { [dim]: added({ light: { shape: 'point', level: 6, colour: [255, 160, 60] } }) },
    spawn_kit: [`${ids.chemicalLights}:glowstick`, dim],
  },
});
