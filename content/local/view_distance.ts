import { viewDistance } from '../lib/view_distance.ts';

// The base set's view distance: the one place its server, its client and its fog take it from.
export default viewDistance({
  horizontal_m: 128,
  vertical_m: 96,
  coarse_beyond_m: [72, 96],
  fog_start_m: 80,
});
