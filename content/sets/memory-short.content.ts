// A client short of memory, for the window UI's shot of the notice that says so (`harness run window-ui`): its
// budget holds a session of the shorter offer and not one of the default.
import { change } from '../lib/overlay.ts';
import short from './short-view-distance.content.ts';

const held = { horizontal_m: 16, vertical_m: 16 };
const wanted = { horizontal_m: 64, vertical_m: 48 };

export default change(short, {
  'client.json': {
    memory_budget: { floor_mib: 64, system_share: 0 },
    world: { view_distance: { ...short['client.json'].world.view_distance, offers: [held, wanted], default: wanted } },
  },
});
