import type { Block } from '../lib/blocks.ts';

export default {
  blocks: {
    concrete: {
      opaque: true,
      emission: 0,
      solid: true,
      shape: 'cube',
      colour: [170, 170, 165],
      ramp_length: 0,
      slopes_from: 'any',
      toughness: { threshold: 16, durability: 160 },
      finish: { panel: [3, 6], rows: [1, 1], upright: false, tone_percent: 7, dirt_colour: [117, 112, 102], dirt_percent: 40, slide_mm: 70 },
    },
  } satisfies Record<string, Block>,
};
