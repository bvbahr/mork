// glow-cave.content.ts with nothing in the hand (scripts/glow.sh glow-cave-unlit): the spawn kit empty, so the player
// in the tunnel is drawn by the cave's own light alone, as dark as the cave.
import { change } from '../lib/overlay.ts';
import glowCave from './glow-cave.content.ts';

export default change(glowCave, {
  'items.json': { spawn_kit: [] },
});
