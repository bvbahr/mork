// frame-eyes.content.ts with terrain meshed coarser from 32 m out and again from 64 m, in place of the base set's
// own (content/local/view_distance.ts; `harness run frame-beam-near` and `frame-beam-glow-near`), to see what
// moving coarse terrain nearer does to the terrain's GPU time with a beam and without.
import { change } from '../lib/overlay.ts';
import frameEyes from './frame-eyes.content.ts';
import { heldView } from '../lib/view_distance.ts';

const { default: view } = frameEyes['client.json'].world.view_distance;

export default change(frameEyes, {
  'client.json': { world: { view_distance: heldView(view, [32, 64]) } },
});
