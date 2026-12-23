// A choice of every part of the view on the short view distance set, for the window UI's view settings pane
// (`harness run window-ui`), whose shot from the player's eyes shows the aimed block's mark (loud-mark.ts). It states its own coarse and fog options: the pane's keys count on them, and a measured
// view's tree, which the suite compiles the sets in, offers one of each.
import { change } from '../lib/overlay.ts';
import { loudMark } from './loud-mark.ts';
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
  'ui.json': { look: { crosshair: { block_mark: loudMark } } },
});
