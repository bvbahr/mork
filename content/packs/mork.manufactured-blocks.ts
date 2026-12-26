import type { Block } from '../lib/blocks.ts';

export default {
  blocks: {
    concrete: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [170, 170, 165], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 16, durability: 160 }, finish: null },
  } satisfies Record<string, Block>,
};
