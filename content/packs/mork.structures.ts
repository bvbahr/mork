import type { Block } from '../lib/blocks.ts';

export default {
  blocks: {
    // A window pane.
    glass: { opaque: false, emission: 0, solid: true, shape: 'cube', colour: [180, 210, 225], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 0, durability: 20 }, finish: null },
    // A ceiling lamp.
    lamp: { opaque: false, emission: 14, solid: true, shape: 'cube', colour: [255, 240, 200], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 0, durability: 10 }, finish: null },
    // A rung ladder on a wall, one block of the four facings.
    ladder: { opaque: false, emission: 0, solid: false, shape: 'ladder', colour: [150, 110, 60], ramp_length: 0, slopes_from: 'any', toughness: { threshold: 1, durability: 40 }, finish: null },
  } satisfies Record<string, Block>,
};
