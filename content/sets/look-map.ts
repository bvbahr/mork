// What the map walk's sets share: the base set from noon on, with the walk at `walk_speed` m/s. No mob is named, so
// none is there, and whoever joins may fly, as in the base set.
import { ids } from '../packs.ts';
import { added, change } from '../lib/overlay.ts';
import base from './base.content.ts';

const torch = `${ids.chemicalLights}:look_torch`;

export function lookMap(walk_speed: number, start_hour = 10) {
  return change(base, {
    'time.json': { day: { start_hour } },
    'actors.json': { kinds: { [`${ids.body}:player`]: { habitus: { walk_speed } } } },
    'server.json': { idle_timeout_ms: 20_000 },
    // By night the player carries a light, as in the study's sets.
    'items.json': start_hour < 20
      ? {}
      : { kinds: { [torch]: added({ light: { shape: 'point', level: 13, colour: [255, 189, 107] } }) }, spawn_kit: [torch] },
    // Meshing the surroundings of a map world outlasts the usual join's limit on a slow host.
    'client.json': { visit: { timeout_ms: 240_000 }, world: { actors: 0 } },
  });
}
