import { viewDistance } from '../lib/view_distance.ts';

// The base set's view distance: the one place its server, its client and its fog take it from.
export default viewDistance({
  offers: [
    { horizontal_m: 64, vertical_m: 48 },
    { horizontal_m: 96, vertical_m: 64 },
    { horizontal_m: 128, vertical_m: 96 },
    { horizontal_m: 160, vertical_m: 96 },
    { horizontal_m: 184, vertical_m: 96 },
  ],
  default: { horizontal_m: 128, vertical_m: 96 },
  coarse: [
    [3 / 8, 5 / 8],
    [9 / 16, 3 / 4],
    [3 / 4, 7 / 8],
  ],
  default_coarse: [9 / 16, 3 / 4],
  fog_starts: [1 / 2, 5 / 8, 3 / 4],
  default_fog_start: 5 / 8,
});
