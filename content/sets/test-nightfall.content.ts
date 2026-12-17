// The test set with a day short enough to watch (server/tests/night.rs): a game day a real minute, and
// night falling over the two game hours after the world's noon start, five seconds of wall time, and each
// day after it the same: a test watches the first dusk it is set up for, so no join is too slow.
import { ids } from '../packs.ts';
import { added, change } from '../lib/overlay.ts';
import test from './test.content.ts';

const night = test['time.json'].day.phases[`${ids.test}:night`];

export default change(test, {
  'time.json': {
    game_time_factor: 1440,
    day: {
      phases: {
        [`${ids.test}:night`]: { at_hour: 14 },
        [`${ids.test}:night_end`]: added({ ...night, at_hour: 10 }),
      },
    },
  },
});
