// `trial-new-ground-wood` by night with the player's flashlight lighting the trees ahead (`harness
// run frame-unsynced trial-new-ground-wood-night-lit`, also ready for `--hand 1`): starts at
// midnight with no zombies and puts the flashlight in both slot 0 (default under `frame-unsynced`)
// and slot 1 (`--hand 1`), shining along +z from the spawn 0.5 m behind the camera.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import wood from './trial-new-ground-wood.content.ts';

const flashlight = `${ids.lightSources}:flashlight`;

export default change(wood, {
  'time.json': { day: { start_hour: 0 } },
  'items.json': { spawn_kit: [flashlight, flashlight] },
});
