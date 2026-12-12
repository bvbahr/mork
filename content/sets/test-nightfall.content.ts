// The test set with a day short enough to watch (server/tests/night.rs): a game day a real minute, and
// night falling over the two game hours after the world's noon start, five seconds of wall time, which a
// client has joined well before.
import { ids } from '../packs.ts';
import { change } from '../lib/overlay.ts';
import test from './test.content.ts';

export default change(test, {
  'time.json': {
    game_time_factor: 1440,
    day: { phases: { [`${ids.test}:night`]: { at_hour: 14 } } },
  },
});
