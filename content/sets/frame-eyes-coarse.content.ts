// frame-eyes.content.ts with terrain meshed coarser from 8 m out and again from 16 m (scripts/frame-players.sh
// beams-coarse), so that the beams of the eight players, which reach 20 m, light coarse faces: no set of the base
// view distance has a beam within reach of coarse terrain, which starts 48 m out there.
import { change } from '../lib/overlay.ts';
import frameEyes from './frame-eyes.content.ts';

export default change(frameEyes, {
  'client.json': { world: { view_distance: { coarse_beyond_m: [8, 16] } } },
});
