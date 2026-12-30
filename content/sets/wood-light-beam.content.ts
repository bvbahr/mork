// `wood-light` by night with the player's flashlight on the trees ahead (`harness run wood-light-beam`), from between
// them alone: from above, the flashlight lights little of what is seen.
import { change } from '../lib/overlay.ts';
import night from './trial-new-ground-wood-night-lit.content.ts';
import { lookingUp } from './wood.ts';

export default change(night, {
  'view.json': { camera: { viewpoints: [lookingUp('wood', 0, 200)] } },
});
