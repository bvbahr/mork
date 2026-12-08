// The test set with its player drawn as the shipped player doll, for the scenarios that watch a doll
// move (server/tests/doll.rs): the test pack's world and kinds, with the player's model, eye height and
// figure taken from the body pack, so the doll here is the one the product ships.
local ids = import '../packs.libsonnet';
local overlay = import '../lib/overlay.libsonnet';
local body = import '../packs/mork.body.libsonnet';
local player = ids.test + ':player';

overlay.change(import 'test.jsonnet', {
  'actors.json': {
    kinds: {
      [player]: {
        model: body.actors.player.model,
        habitus: { eye_height: body.actors.player.habitus.eye_height },
      },
    },
  },
  'figures.json': { kinds: { [player]: overlay.new(body.figures.player) } },
})
