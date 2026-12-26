import type { Block } from '../lib/blocks.ts';

export default {
  blocks: {
    brick: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [150, 70, 55], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 12, durability: 80 }, finish: null },
    wood: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [196, 156, 108], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 9, durability: 80 }, finish: null },
  } satisfies Record<string, Block>,
};
