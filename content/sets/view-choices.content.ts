// A choice of every part of the view on the short view distance set, for the window UI's view settings pane
// (`harness run window-ui`). It states its own coarse and fog options: the pane's keys count on them, and a measured
// view's tree, which the suite compiles the sets in, offers one of each.
import { change } from '../lib/overlay.ts';
import short from './short-view-distance.content.ts';

export default change(short, {
  'client.json': {
    world: {
      view_distance: {
        ...short['client.json'].world.view_distance,
        coarse: [
          [3 / 8, 5 / 8],
          [9 / 16, 3 / 4],
          [3 / 4, 7 / 8],
        ],
        default_coarse: [9 / 16, 3 / 4],
        fog_starts: [1 / 2, 5 / 8, 3 / 4],
        default_fog_start: 5 / 8,
      },
    },
  },
});
