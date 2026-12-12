// The eight players' frame from the eyes (scripts/frame-players.sh eyes): players.ts's eight seats, with no
// measured viewpoint, so that the windowed client, given --eyes, sees from its own player's eyes in the eighth seat,
// its own body drawn below them.
import { change } from '../lib/overlay.ts';
import base from './base.content.ts';
import { changes } from './players.ts';

export default change(base, changes);
