// The eight players' frame (`harness run frame-players`): players.ts's eight seats, framed whole from
// in front and above by the one viewpoint, where the camera stays for the visit, so that the frame holds eight
// animated dolls in view, the windowed client's own drawn whole as a camera path draws it. No viewpoint measures a
// window: the builders' edits keep a chunk of the view being meshed again, which would hold a window's warm-up off
// for good, so the run reads the frame over its whole visit, as the standing frame scenario does.
import { change } from '../lib/overlay.ts';
import newGround from './new-ground.ts';
import { changes, hips, middleX, rowZ } from './players.ts';

export default change(change(newGround, changes), {
  'view.json': {
    camera: {
      viewpoints: [{
        name: 'players',
        eye_m: [middleX, hips + 2.6, rowZ + 8.75],
        target_m: [middleX, hips, rowZ],
        hold_ms: 1500,
      }],
    },
  },
});
