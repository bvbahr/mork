// Night evidence (`harness run sky-night`): the window runs' short view distance, its world started at midnight,
// so the open sky is the moon's and caves are black; day.content.ts is the same at noon.
import { change } from '../lib/overlay.ts';
import shortViewDistance from './short-view-distance.content.ts';

export default change(shortViewDistance, {
  'time.json': { day: { start_hour: 0 } },
});
