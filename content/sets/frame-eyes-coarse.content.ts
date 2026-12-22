// frame-eyes.content.ts with terrain meshed coarser from 8 m out and again from 16 m (`harness run
// frame-beams-coarse`), so that the beams of the eight players, which reach 20 m, light coarse faces:
// no set of the base view distance has a beam within reach of coarse terrain, which starts at least 48 m
// out there (content/local/view_distance.ts).
import { change } from '../lib/overlay.ts';
import frameEyes from './frame-eyes.content.ts';
import { heldView } from '../lib/view_distance.ts';

const { default: view } = frameEyes['client.json'].world.view_distance;

export default change(frameEyes, {
  'client.json': { world: { view_distance: heldView(view, [8, 16]) } },
});
