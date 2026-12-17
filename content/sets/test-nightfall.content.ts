// The test set with a day short enough to watch (server/tests/night.rs): a game day a real minute, in two
// halves alike, each a dusk of two game hours after its noon, five seconds of wall time, then a night of nine
// hours and a dawn of one. A test set up too late for one dusk waits at most half a day for the next.
import { ids } from '../packs.ts';
import { added, change } from '../lib/overlay.ts';
import test from './test.content.ts';

const { day, night } = {
  day: test['time.json'].day.phases[`${ids.test}:day`],
  night: test['time.json'].day.phases[`${ids.test}:night`],
};

export default change(test, {
  'time.json': {
    game_time_factor: 1440,
    day: {
      phases: {
        [`${ids.test}:night`]: { at_hour: 14 },
        [`${ids.test}:night_end`]: added({ ...night, at_hour: 23 }),
        [`${ids.test}:dawn`]: added({ ...day, at_hour: 0 }),
        [`${ids.test}:dusk_night`]: added({ ...night, at_hour: 2 }),
        [`${ids.test}:dusk_night_end`]: added({ ...night, at_hour: 11 }),
      },
    },
  },
});
