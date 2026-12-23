// A client short of memory, for the window UI's shot of the notice that says so (`harness run window-ui`): its
// budget holds a session of the shorter offer and not one of the default. Its viewpoint stands beside the ground that a
// player looking down from the spawn aims at, which is no aim of the camera's: the shot shows no mark (loud-mark.ts).
import { change } from '../lib/overlay.ts';
import { loudMark } from './loud-mark.ts';
import short from './short-view-distance.content.ts';

const held = { horizontal_m: 16, vertical_m: 16 };
const wanted = { horizontal_m: 64, vertical_m: 48 };

export default change(short, {
  'client.json': {
    memory_budget: { floor_mib: 64, system_share: 0 },
    world: { view_distance: { ...short['client.json'].world.view_distance, offers: [held, wanted], default: wanted } },
  },
  'view.json': {
    camera: {
      // The spawn's ground in the lower half, below the text over the picture.
      viewpoints: [{ name: 'spawn', eye_m: [5, -10, 1.5], target_m: [0, -12, 1.5], hold_ms: 1500 }],
    },
  },
  'ui.json': { look: { crosshair: { block_mark: loudMark } } },
});
