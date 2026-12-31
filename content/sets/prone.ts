// The two parts of a player who can lie down and crawl, for the sets the tests of it run. No shipped kind has them.
import { added } from '../lib/overlay.ts';

export const lyingPlayer = {
  lying: added({ eye_height: 0.29 }),
  prone: added({ speed: 0.8, acceleration: 10, down_s: 0.5, up_s: 1.0 }),
};
