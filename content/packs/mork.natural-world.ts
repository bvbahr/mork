import type { Block } from '../lib/blocks.ts';

export default {
  blocks: {
    stone: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [165, 153, 132], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 20, durability: 240 }, finish: null },
    gravel: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [128, 128, 132], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 20, durability: 240 }, finish: null },
    dirt: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [121, 85, 58], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 1, durability: 40 }, finish: null },
    grass: { opaque: true, emission: 0, solid: true, shape: 'cube', colour: [96, 140, 64], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 1, durability: 40 }, finish: null },
  } satisfies Record<string, Block>,
};
