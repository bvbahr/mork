// Carried light by night (scripts/glow.sh glow): doll-grounded.content.ts's watched player on its level pad, the
// glowstick of the spawn kit in its hand, in a world started at midnight, so the pad is lit by the glowstick
// and the moon alone; glow-unlit.content.ts is the same with an empty spawn kit.
import { change } from '../lib/overlay.ts';
import dollGrounded from './doll-grounded.content.ts';

export default change(dollGrounded, {
  'time.json': { day: { start_hour: 0 } },
  'client.json': { window: { width: 1280, height: 720 } },
  'view.json': { render: { width: 1280, height: 720 } },
});
