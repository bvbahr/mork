// glow.content.ts with the flashlight of the spawn kit's second slot in the watched player's hand
// (`harness run glow-beam`): its cone lights the pad and what lies beyond it, which the never-darker check
// judges against the sim's walk, as it does the glowstick's grid. A passive `mork.bestiary:gorehorn` stands
// at voxel column (-29, -35), 6.5 m down the beam past the natural ridge at z -42..-38, so its legs and
// hands lie behind the ridge while its torso, head and forearms are lit: the `across` viewpoint frames it
// so a wrong bone index in the actor shader darkens a lit limb and fails the check.
// These numbers hold for the base set's terrain seed and the gorehorn's rig: a change to either moves them.
import { added, change } from '../lib/overlay.ts';
import glow from './glow.content.ts';

export default change(glow, {
  'server.json': {
    world: {
      mobs: {
        'glow-beam:half_hidden': added({ kind: 'mork.bestiary:gorehorn', x: -29, z: -35, heading_deg: 180 }),
      },
    },
  },
  'view.json': {
    camera: {
      viewpoints: [
        ...glow['view.json'].camera.viewpoints.slice(0, 1),
        { name: 'across', eye_m: [-10.25, -32.2, -19.5], target_m: [-14.25, -32.6, -17.25], hold_ms: 1000 },
      ],
    },
  },
});
