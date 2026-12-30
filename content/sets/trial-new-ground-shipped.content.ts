// `trial-new-ground` at the view the game ships with (`harness run frame-unsynced trial-new-ground-shipped`): the
// shipped statement itself, as trial-view-shipped has it over the old ground, which no measured view stands in for.
import shipped from '../local/view_distance.ts';
import { change } from '../lib/overlay.ts';
import trial from './trial-new-ground.content.ts';

export default change(trial, {
  'server.json': { world: { view_distance: shipped.server } },
  'client.json': { world: { view_distance: shipped.client } },
});
