// `trial-new-ground-wood-night-lit` at the view the game ships with (`harness run frame-unsynced
// trial-new-ground-wood-night-lit-shipped`), as trial-new-ground-shipped has the horizon.
import shipped from '../local/view_distance.ts';
import { change } from '../lib/overlay.ts';
import trial from './trial-new-ground-wood-night-lit.content.ts';

export default change(trial, {
  'server.json': { world: { view_distance: shipped.server } },
  'client.json': { world: { view_distance: shipped.client } },
});
