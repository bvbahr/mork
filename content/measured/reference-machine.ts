import { viewDistance } from '../lib/view_distance.ts';

// The view the reference machine measures at: the one statement every budget is judged against
// (D-CBCY4M2MH23FPM7A), kept as it was before the shipped default moved. It stands in for
// `content/local/view_distance.ts` in a tree of its own, which deploy and the suite select.
export default viewDistance({
  horizontal_m: 128,
  vertical_m: 48,
  coarse_beyond_m: [48, 96],
  fog_start_m: 80,
});
