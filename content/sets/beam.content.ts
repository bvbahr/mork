// The beam's measurement (scripts/frame-players.sh beam and beam-glow, task/beam): frame-eyes.content.ts's eight seats
// with a flashlight in the spawn kit's second slot, so that the windowed client wields it from its eyes, its beam
// over the roof it builds at, beside the glowsticks of the seven others; or wields the glowstick like them. The
// flashlight is no item of the base set's until its cost is judged (the owner's core-then-measure, 2026-12-11).
import { ids } from '../packs.ts';
import { added, change } from '../lib/overlay.ts';
import frameEyes from './frame-eyes.content.ts';

const flashlight = `${ids.chemicalLights}:flashlight`;

export default change(frameEyes, {
  'items.json': {
    kinds: {
      [flashlight]: added({
        light: { shape: { cone: { half_angle_degrees: 30, range_m: 20 } }, level: 15, colour: [255, 241, 216] },
      }),
    },
    spawn_kit: [`${ids.chemicalLights}:glowstick`, flashlight],
  },
});
