// `trial-town-street` at midnight, lit by the flashlight in the player's hand (`harness run
// town-street-night-lit`): the kit's first slot holds it, so the player has it in hand as it joins.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import day from './trial-town-street.content.ts';

const flashlight = `${ids.lightSources}:flashlight`;

export default change(day, {
  'time.json': { day: { start_hour: 0 } },
  'items.json': { spawn_kit: [flashlight, flashlight] },
});
