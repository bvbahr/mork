// `trial-struck-near` at midnight, lit by the player's flashlight (`harness run
// frame-struck-near-night`).
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import near from './trial-struck-near.content.ts';

export default change(near, {
  'time.json': { day: { start_hour: 0 } },
  'items.json': { spawn_kit: [`${ids.lightSources}:flashlight`] },
});
