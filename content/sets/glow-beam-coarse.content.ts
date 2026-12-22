// glow-beam.content.ts with terrain meshed one step coarser from the chunks around the viewer's own, and two from a
// chunk past those (`harness run glow-beam-coarse`), so that the flashlight's cone, which reaches 20 m, lights
// faces of both coarse levels: the never-darker check judges them against the voxels they stand for. A distance
// rounds up to whole chunks of 8 m, so 0 is the viewer's chunk alone and 8 m the ring round it.
import { change } from '../lib/overlay.ts';
import glowBeam from './glow-beam.content.ts';
import { heldView } from '../lib/view_distance.ts';

const { default: view } = glowBeam['client.json'].world.view_distance;

export default change(glowBeam, {
  'client.json': { world: { view_distance: heldView(view, [0, 8]) } },
});
