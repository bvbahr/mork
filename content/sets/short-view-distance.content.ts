// A short view distance on the base set, for runs that must not wait for the base set's view distance
// to fill: the window smoke, UI and play runs (`harness run window-smoke`, `harness run window-ui`, `harness run window-play`),
// the `day` and `night` sets (`day.content.ts`, `night.content.ts`), the Windows stage
// (`scripts/windows-stage.sh`) and CI's `windows-run` job (`.github/workflows/ci.yml`).
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

const short = { horizontal_m: 16, vertical_m: 16 };

// Two offers, so that there is a choice to make, and every coarse option the base has.
export default change(base, {
  'client.json': {
    world: {
      view_distance: {
        ...base['client.json'].world.view_distance,
        offers: [{ horizontal_m: 8, vertical_m: 8 }, short],
        default: short,
      },
    },
  },
});
