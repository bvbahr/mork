// frame-eyes.content.ts with terrain meshed coarser from 32 m out and again from 64 m, in place of the base set's
// own (content/local/view_distance.ts; `harness run frame-beam-near` and `frame-beam-glow-near`), to see what
// moving coarse terrain nearer does to the terrain's GPU time with a beam and without.
import { change } from '../lib/overlay.ts';
import frameEyes from './frame-eyes.content.ts';

export default change(frameEyes, {
  'client.json': { world: { view_distance: { coarse_beyond_m: [32, 64] } } },
});
