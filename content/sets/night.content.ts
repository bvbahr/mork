// Night evidence (`harness run sky-night`): day.content.ts's view and world, started at midnight, so the open sky is
// the moon's; black caves are the enclosed sets' to show.
import { change } from '../lib/overlay.ts';
import day from './day.content.ts';

export default change(day, {
  'time.json': { day: { start_hour: 0 } },
});
