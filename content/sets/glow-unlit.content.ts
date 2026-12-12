// glow.content.ts with nothing in the hand (scripts/glow.sh glow-unlit): the spawn kit empty, so the pad is lit by the
// moon alone, the picture glow.content.ts's is held against.
import { change } from '../lib/overlay.ts';
import glow from './glow.content.ts';

export default change(glow, {
  'items.json': { spawn_kit: [] },
});
