// Trial view distance for 60 m and 120 m roof shots (task/roof-shape): draws 1 m coarse cells from 40 m on
// and never coarser than 1 m (DESIGN.md section 5), keeping look-day's lighting and fog start.
import { change } from '../lib/overlay.ts';
import { viewDistance } from '../lib/view_distance.ts';
import { lookStudy } from './look-study.ts';

const far = viewDistance({
  horizontal_m: 144,
  vertical_m: 96,
  coarse_beyond_m: [40, 144],
  fog_start_m: 80,
});

export default change(lookStudy(12), {
  'server.json': { world: { view_distance: far.server } },
  'client.json': { visit: { centre: [6, -1, 28] }, world: { view_distance: far.client } },
  'view.json': { fog: far.fog },
});
