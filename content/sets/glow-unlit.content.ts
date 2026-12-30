// glow.content.ts with nothing in the hand (`harness run glow-unlit`): the spawn kit empty, so the pad is lit by the
// moon alone, the picture glow.content.ts's is held against; and every kind drawn at once, so that both ways of drawing
// an actor are judged.
import { change } from '../lib/overlay.ts';
import glow from './glow.content.ts';

export default change(glow, {
  'items.json': { spawn_kit: [] },
  'client.json': { world: { actor_depth_first_vertices: 0 } },
});
