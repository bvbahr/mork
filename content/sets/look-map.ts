// What the map walk's sets share: the base set from noon on, with the walk at `walk_speed` m/s. No mob is named, so
// none is there, and whoever joins may fly, as in the base set.
import { ids } from '../packs.ts';
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

export function lookMap(walk_speed: number) {
  return change(base, {
    'time.json': { day: { start_hour: 10 } },
    'actors.json': { kinds: { [`${ids.body}:player`]: { habitus: { walk_speed } } } },
    'server.json': { idle_timeout_ms: 20_000 },
    'client.json': { world: { actors: 0 } },
  });
}
