// A short view distance on the base set, for runs that must not wait for the base set's view distance
// to fill: the window smoke, UI and play runs (`harness run window-smoke`, `harness run window-ui`, `harness run window-play`),
// the `day` and `night` sets (`day.content.ts`, `night.content.ts`), the Windows stage
// (`scripts/windows-stage.sh`) and CI's `windows-run` job (`.github/workflows/ci.yml`).
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';

export default change(base, {
  'client.json': { world: { view_distance: { horizontal_m: 16, vertical_m: 16 } } },
});
