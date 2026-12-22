// Day evidence (`harness run sky-day`): a short view distance whose fog, which ends where it does, lies past the
// ground the base's viewpoints look at, its world started at noon, the open sky full and caves black;
// night.content.ts is the same at midnight.
import { change } from '../lib/overlay.ts';
import { narrowedView } from '../lib/view_distance.ts';
import base from './base.content.ts';

const view = narrowedView(base['client.json'].world.view_distance, { horizontal_m: 40, vertical_m: 32 });

export default change(base, {
  'client.json': { world: { view_distance: view } },
  'time.json': { day: { start_hour: 12 } },
});
