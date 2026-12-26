import type { Block } from '../lib/blocks.ts';

export default {
  blocks: {
    brick: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [150, 70, 55], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 4, durability: 80 } },
  } satisfies Record<string, Block>,
};
