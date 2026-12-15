// What the trial sets share (trial-actors, trial-view-<m>): the base set, held on one measured viewpoint. A trial
// raises one dimension rung by rung and reads the frame over a steady window at that viewpoint (view.json's
// `measure`): it opens once the view distance is whole and meshed and the warm-up has passed, and closes after the
// window and the least frames, whichever is later, or at the longest, short. The viewpoint's hold is within the
// warm-up, so its shot is drawn before the window opens.
import { change, type Changes } from '../lib/overlay.ts';
import base from './base.content.ts';

const measure = { warmup_ms: 3000, window_ms: 20000, least_frames: 1200, longest_ms: 60000 };

interface Viewpoint {
  name: string;
  eye_m: number[];
  target_m: number[];
}

// The base set with `changes` laid over it, held on the one measured viewpoint `viewpoint`.
function trialSet(viewpoint: Viewpoint, changes: Changes<typeof base>) {
  // Not written inline: the base's viewpoints have no `measure`, which a literal's excess check would refuse.
  const measured = { ...viewpoint, hold_ms: 1500, measure };
  return change(change(base, { 'view.json': { camera: { viewpoints: [measured] } } }), changes);
}

// The actors trial: the crowd stands on its grid from the visit's centre chunk's corner, all of one kind, the
// horde's mob, framed from above one corner. The count is the rung's, given to `harness run crowd`;
// the set's is the one a run without a count draws, whose grid of 2.6 m (capi/src/crowd.rs) the
// viewpoint frames whole.
export const actors = trialSet({ name: 'crowd', eye_m: [-14, 40, -14], target_m: [21, 9, 21] }, {
  'client.json': { world: { actors: 256, actor_kind: 'mork.bestiary:bogling' } },
});

// The view trial's rung of `metres` on the ground: the client sees that far and the server lets it, 48 m up and
// down throughout (D-CBCY4M2MH23FPM7A's), the coarse rings and the fog scaled with it as the base set's are to
// its 128 m; no crowd, so the frame is the terrain's. The viewpoint stands over the visit's centre and looks
// along the horizon.
export function view(metres: number) {
  return trialSet({ name: 'horizon', eye_m: [8, 30, 8], target_m: [8 + 200, 22, 8] }, {
    'server.json': { world: { view_distance: { horizontal_m: metres } } },
    'client.json': {
      world: {
        actors: 0,
        view_distance: { horizontal_m: metres, coarse_beyond_m: [(metres * 3) / 8, (metres * 3) / 4] },
      },
    },
    'view.json': { fog: { start_m: (metres * 5) / 8, end_m: metres } },
  });
}
