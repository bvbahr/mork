// The test set with its player drawn as the base set's player doll, for the scenarios that watch a doll
// move (server/tests/doll.rs): the test content pack's world and kinds, with the player's model, eye
// height and doll entry taken from the body content pack, so the doll here is the one the base set draws.
import { ids } from '../packs.ts';
import { added, change } from '../lib/overlay.ts';
import body from '../packs/mork.body.ts';
import test from './test.content.ts';

const player = `${ids.test}:player`;

export default change(test, {
  'actors.json': {
    kinds: {
      [player]: {
        model: body.actors.player.model,
        habitus: { eye_height: body.actors.player.habitus.eye_height },
      },
    },
  },
  'dolls.json': { kinds: { [player]: added(body.dolls.player) } },
});
