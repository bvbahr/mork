// What B256, bashing's tick, runs on (server/tests/support/world/besieged.rs): the new ground, so that its hunter is
// the game's zombie as shipped, with its glass as tough as its wood, for the upper half of the run's walls, which a
// hunter looks through. A block of either takes six hits, not the shipped wood's eight, so that the run's hits break
// blocks often enough that chance does not decide its floor on the ticks with a break. A new world starts at noon:
// hunters are raised by sight, outside a wall 8 m from their players, and dusk shortens it.
import { change } from '../lib/overlay.ts';
import { ids } from '../packs.ts';
import buildingBlocks from '../packs/mork.building-blocks.ts';
import newGround from './new-ground.ts';

const toughness = { ...buildingBlocks.blocks.wood.toughness, durability: 60 };

export default change(newGround, {
  'blocks.json': {
    [`${ids.buildingBlocks}:wood`]: { toughness },
    [`${ids.structures}:glass`]: { toughness },
  },
  'time.json': { day: { start_hour: 12 } },
});
