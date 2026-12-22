// The change day-enclosed.content.ts and night-enclosed.content.ts make: one viewpoint down a tunnel of the base
// world (terrain seed 1618033988749) whose view, 70 by 40 degrees about its axis, crosses only air of
// light level 0 to walls up to 15.75 m off, as a probe of the lit world found it; and a view distance of 24 m
// with fog from 4 m of it, so that walls both before the fog and deep in it are in the shot.
import { fogFrom, narrowedView } from '../lib/view_distance.ts';
import base from './base.content.ts';

const view = narrowedView(base['client.json'].world.view_distance, { horizontal_m: 24, vertical_m: 24 });

export default {
  'client.json': { world: { view_distance: { ...view, ...fogFrom(4 / 24) } } },
  'view.json': {
    camera: {
      viewpoints: [
        { name: 'enclosed', eye_m: [-24.25, -31.25, 14.25], target_m: [-40, -31.25, 14], hold_ms: 1500 },
      ],
    },
  },
};
