// white-pixels.content.ts with every chunk in view meshed at every voxel, no coarse ring, to tell a seam between
// detail levels from other gaps (task/white-pixels, never merged).
import { change } from '../lib/overlay.ts';
import whitePixels from './white-pixels.content.ts';

export default change(whitePixels, {
  'client.json': { world: { view_distance: { coarse_beyond_m: [200, 300] } } },
});
