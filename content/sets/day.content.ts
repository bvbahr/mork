// Day evidence (`harness run sky-day`): the window runs' short view distance, its world started at noon, the
// open sky full and caves black; night.content.ts is the same at midnight.
import { change } from '../lib/overlay.ts';
import shortViewDistance from './short-view-distance.content.ts';

export default change(shortViewDistance, {
  'time.json': { day: { start_hour: 12 } },
});
