// `trial-town-street-walk` in a window of 1920x1080 over a world still drawn at 1280x720
// (`harness run town-street-walk-1080`), the size that the window's pass has its limit at (D-CBCY4M2MH23FPM7A).
import { change } from '../lib/overlay.ts';
import walk from './trial-town-street-walk.content.ts';

export default change(walk, {
  'client.json': { window: { width: 1920, height: 1080 } },
  'view.json': { render: { width: 1280, height: 720 } },
});
