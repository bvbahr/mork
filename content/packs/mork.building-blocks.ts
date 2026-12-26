import type { Block } from '../lib/blocks.ts';

export default {
  blocks: {
    brick: {
      opaque: true,
      emission: 0,
      solid: true,
      shape: 'cube',
      colour: [150, 70, 55],
      ramp_length: 0,
      slopes_from: 'any',
      toughness: { threshold: 12, durability: 80 },
      finish: { panel: [1, 2], rows: [1, 1], upright: false, tone_percent: 17, dirt_colour: [84, 64, 58], dirt_percent: 25, slide_mm: 30 },
    },
    wood: {
      opaque: true,
      emission: 0,
      solid: true,
      shape: 'cube',
      colour: [196, 156, 108],
      ramp_length: 0,
      slopes_from: 'any',
      toughness: { threshold: 9, durability: 80 },
      finish: { panel: [1, 3], rows: [1, 2], upright: false, tone_percent: 17, dirt_colour: [70, 60, 48], dirt_percent: 20, slide_mm: 70 },
    },
  } satisfies Record<string, Block>,
};
