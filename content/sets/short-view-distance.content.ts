// A short view distance, for the runs that must not wait for the base set's to fill: the window
// smoke, UI and play runs (window-smoke.sh, window-ui.sh, window-play.sh), whose software renderer
// draws a few frames a second, and the client's session scenarios (`harness run client-test`), which are
// about how a session starts and ends.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'client.json': { world: { view_distance: { horizontal_m: 16, vertical_m: 16 } } },
});
