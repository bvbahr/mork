// glow.content.ts on `places.crest` with the flashlight of the spawn kit's second slot in the watched player's hand
// (`harness run glow-beam`): its cone lights the rise and what lies beyond it, which the never-darker check judges
// against the sim's walk, as it does the glowstick's grid. A passive `mork.bestiary:gorehorn` stands at voxel column
// (-3056, -3842), 7 m down the beam past the crest at z -3850, so its legs lie behind the crest while its torso, head
// and forearms are lit: the `across` viewpoint frames it so a wrong bone index in the actor shader darkens a lit limb
// and fails the check.
import { added, change } from '../lib/overlay.ts';
import glow from './glow.content.ts';
import places from './places.ts';

const [X, Z] = places.crest.spawn;
const Y = places.crest.ground;
const x = (X + 0.5) / 2;
const z = (Z + 0.5) / 2;
const floor = (Y + 1) / 2;
const [GX, GZ] = places.crest.tops[1].at;
const gx = (GX + 0.5) / 2;
const gz = (GZ + 0.5) / 2;
const gfloor = (places.crest.tops[1].top + 1) / 2;

export default change(glow, {
  'server.json': {
    players: { spawn_x: X, spawn_z: Z, spawn_spacing_voxels: 32 },
    world: {
      mobs: {
        'glow-beam:half_hidden': added({ kind: 'mork.bestiary:gorehorn', x: GX, z: GZ, heading_deg: 180 }),
      },
    },
  },
  'client.json': {
    visit: { centre: [Math.floor(X / 16), Math.floor(Y / 16), Math.floor(Z / 16)] },
  },
  'view.json': {
    camera: {
      viewpoints: [
        { name: 'corner', eye_m: [x + 2.8, floor + 1.708, z + 2.8], target_m: [x, floor + 0.9, z], hold_ms: 1000 },
        { name: 'across', eye_m: [gx + 4.0, gfloor + 2.3, gz - 2.25], target_m: [gx, gfloor + 1.6, gz], hold_ms: 1000 },
      ],
    },
  },
});
