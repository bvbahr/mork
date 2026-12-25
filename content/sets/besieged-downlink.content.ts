// What R256 besieging, the downlink, runs on (server/tests/support/world/besieged/downlink.rs): B256's set with a block
// of its walls taking twelve hits, twice B256's. Its ring is thinner than B256's, so that more of the horde is close to
// its players from the start, and tougher, so that it lasts the wait for the horde to reach them all.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import buildingBlocks from '../packs/mork.building-blocks.ts';
import besieged from './besieged.content.ts';

const toughness = { ...buildingBlocks.blocks.brick.toughness, durability: 120 };

export default change(besieged, {
  'blocks.json': {
    [`${ids.buildingBlocks}:brick`]: { toughness },
    [`${ids.structures}:glass`]: { toughness },
  },
});
