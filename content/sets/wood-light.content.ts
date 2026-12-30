// The trees and rocks under the never-darker check (`harness run wood-light`): `trial-new-ground-wood` with no window
// measured, seen from between its trees and from 30 m over them, where they stand to the end of the view distance and
// past the chunks held. Both look up, so that trees fill the picture: the check can't judge most of natural ground,
// whose points lie in shut voxels, and fails a frame with much of it (B-X5YOHU53PHIWSSTY).
import { change } from '../lib/overlay.ts';
import wood from './trial-new-ground-wood.content.ts';
import { lookingUp } from './wood.ts';

export default change(wood, {
  'view.json': { camera: { viewpoints: [lookingUp('wood', 0, 200), lookingUp('over', 30, 90)] } },
});
